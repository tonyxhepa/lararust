use app::actions::benchmarks::evaluate_sql;
use app::config::benchmarks::{find_task, sorted_tasks};
use app::jobs::EvaluateBenchmark;
use app::models::{BenchmarkRun, User};
use laravel::http::{Method, client};
use laravel::model::{create, update};
use laravel::queue::QueueFake;
use laravel::testing::prelude::*;
use laravel::{process, queue};

fn local_app() -> Application {
    app::testing::configure()
        .with_env("BENCH_ALLOW_LOCAL_GUEST", "true")
        .create()
}

fn openrouter_app() -> Application {
    app::testing::configure()
        .with_env("BENCH_OPENROUTER_KEY", "test-key")
        .create()
}

fn no_openrouter_app() -> Application {
    app::testing::configure().with_env("BENCH_OPENROUTER_KEY", "").create()
}

fn opencode_app() -> Application {
    app::testing::configure()
        .with_env("BENCH_OPENCODE_BINARY", "bench-opencode-test")
        .create()
}

fn omlx_app() -> Application {
    app::testing::configure()
        .with_env("BENCH_OMLX_URL", "http://localhost:8800")
        .with_env("BENCH_OMLX_KEY", "")
        .create()
}

fn ollama_custom_url_app() -> Application {
    app::testing::configure()
        .with_env("BENCH_OLLAMA_URL", "http://localhost:11434")
        .create()
}

#[laravel::test]
async fn home_renders_benchmarks_with_tasks_ordered_easy_to_expert(app: Application) -> laravel::Result<()> {
    app.seed(app::seeders::benchmark_runs).await;

    let expected_names: Vec<String> = sorted_tasks().into_iter().map(|t| t.name.to_owned()).collect();

    app.get("/?view=tasks")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Benchmarks")
        .equals("current", "tasks")
        .equals("sample", true)
        .satisfies("tasks", |tasks: Vec<serde_json::Value>| {
            let names: Vec<String> = tasks
                .iter()
                .filter_map(|t| t.get("name").and_then(|v| v.as_str()).map(ToOwned::to_owned))
                .collect();
            names == expected_names
        });

    Ok(())
}

#[laravel::test]
async fn a_guest_can_evaluate_sql_reference_solutions_and_inspect_fixtures(app: Application) -> laravel::Result<()> {
    for task in [
        "revenue",
        "repeat",
        "latest",
        "ranking",
        "coverage",
        "streak",
        "prerequisites",
        "occupancy",
        "critical_paths",
        "median",
        "sessions",
        "booking_gaps",
    ] {
        let results = evaluate_sql(
            find_task(task).unwrap().solution,
            find_task(task).unwrap().solution,
            Some(task),
        )
        .await
        .expect("sql reference evaluation should succeed");
        assert_eq!(results.len(), 4, "task {task}");
        assert!(
            results.iter().all(|c| c.passed && c.message == "Matched expected rows"),
            "task {task} failed: {results:?}"
        );
    }

    let response = app
        .post("/benchmarks")
        .form([("model", "reference"), ("task", "revenue")])
        .await;
    response.assert_redirect();

    let run = BenchmarkRun::query().first_or_fail().await?;
    assert_eq!(run.status, "completed");
    assert_eq!(run.passed, 4);
    assert_eq!(run.checks, 4);
    assert_eq!(run.cost_usd, Some(0.0));

    app.get(format!("/?view=runs&workspace=personal&detail={}", run.id))
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("sample", false)
        .equals("detail.status", "completed")
        .equals("detail.passed", 4)
        .equals("detail.checks", 4);

    app.get("/?view=leaderboard&workspace=personal")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("ranking", 0);

    Ok(())
}

#[laravel::test]
async fn sql_evaluator_scores_incorrect_queries_and_rejects_writes(_app: Application) -> laravel::Result<()> {
    let reference = find_task("revenue").unwrap().solution;

    let cases = [
        (
            "SELECT region, SUM(amount) FROM orders GROUP BY region ORDER BY SUM(amount) DESC, region",
            2,
        ),
        ("DELETE FROM orders", 0),
        ("SELECT region FROM orders WHERE 0", 0),
    ];

    for (query, expected_passed) in cases {
        let results = evaluate_sql(query, reference, Some("revenue"))
            .await
            .expect("sql sandbox should execute");
        let passed = results.iter().filter(|c| c.passed).count();
        assert_eq!(passed, expected_passed, "query: {query}");
    }

    let advanced = [
        (
            "coverage",
            "SELECT room, MIN(starts), MAX(ends), COUNT(*) FROM bookings GROUP BY room ORDER BY room",
            1,
        ),
        (
            "prerequisites",
            "SELECT dependent, prerequisite, 1 FROM dependencies ORDER BY dependent, prerequisite",
            0,
        ),
        (
            "median",
            "WITH daily AS (SELECT customer, day, SUM(amount) AS total FROM purchases GROUP BY customer, day) SELECT customer, day, AVG(total) OVER (PARTITION BY customer ORDER BY day RANGE BETWEEN 6 PRECEDING AND CURRENT ROW) FROM daily ORDER BY customer, day",
            1,
        ),
    ];

    for (task, candidate, expected_passed) in advanced {
        let results = evaluate_sql(candidate, find_task(task).unwrap().solution, Some(task))
            .await
            .expect("advanced sql evaluation should succeed");
        let passed = results.iter().filter(|c| c.passed).count();
        assert_eq!(passed, expected_passed, "task: {task}");
        for case in results {
            assert!(
                case.message == "Matched expected rows" || case.message == "Result differs from expected rows",
                "unexpected message: {}",
                case.message
            );
        }
    }

    for (task, candidate) in [
        (
            "sessions",
            "SELECT customer, MIN(day), MAX(day), COUNT(DISTINCT day), SUM(amount) FROM purchases GROUP BY customer ORDER BY customer",
        ),
        (
            "booking_gaps",
            "WITH gaps AS (SELECT room, starts, LAG(ends) OVER (PARTITION BY room ORDER BY starts, id) AS prior_end FROM bookings) SELECT room, prior_end, starts, starts-prior_end FROM gaps WHERE starts > prior_end ORDER BY room, prior_end",
        ),
    ] {
        let results = evaluate_sql(candidate, find_task(task).unwrap().solution, Some(task))
            .await
            .expect("sql evaluation should succeed");
        assert!(
            results.iter().any(|c| !c.passed),
            "incomplete solution should fail at least one fixture for {task}"
        );
    }

    Ok(())
}

#[laravel::test(app = openrouter_app)]
async fn completed_cloud_evaluations_record_usage_pricing_and_pass_rate(app: Application) -> laravel::Result<()> {
    let sql = find_task("critical_paths").unwrap().solution;
    let http = client::fake()
        .with(
            "https://openrouter.ai/api/v1/chat/completions",
            json!({
                "choices": [{ "message": { "content": format!("```sql\n{sql}\n```") } }],
                "usage": { "prompt_tokens": 100, "completion_tokens": 50 },
            }),
        )
        .prevent_stray_requests();

    let user = User::factory().create().await?;

    app.post("/benchmarks")
        .acting_as(&user)
        .form([("model", "claude"), ("task", "critical_paths")])
        .await
        .assert_redirect();

    let run = BenchmarkRun::query().first_or_fail().await?;
    assert_eq!(run.status, "completed");
    assert_eq!(run.passed, 4);
    assert_eq!(run.checks, 4);
    assert_eq!(run.input_tokens, Some(100));
    assert_eq!(run.output_tokens, Some(50));
    assert_eq!(run.workspace, format!("user-{}", user.id));
    assert!((run.cost_usd.unwrap() - 0.00105).abs() < 1e-9);

    // Re-running a completed job must be a no-op...
    EvaluateBenchmark { run_id: run.id }.handle().await?;
    http.assert_sent_count(1);
    http.assert_sent(|req| {
        req.data()["messages"][1]["content"]
            .as_str()
            .is_some_and(|s| s.contains("CREATE TABLE dependencies ("))
    });

    app.get("/?view=leaderboard&workspace=personal")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("ranking", 1)
        .equals("ranking.0.accuracy", 100.0);

    Ok(())
}

#[laravel::test]
async fn ollama_thinking_blocks_and_reasoning_failures_are_handled_cleanly(app: Application) -> laravel::Result<()> {
    let sql = find_task("median").unwrap().solution;
    let user = User::factory().create().await?;

    let http = client::fake()
        .with(
            "*/api/chat",
            client::sequence()
                .push(json!({ "message": { "content": format!("SELECT 1;\n</think>\n```sql\n{sql}\n```") } }))
                .push(json!({ "message": { "content": "<think>Use the daily totals.</think>\n```sql\nSELECT '</think>'\n```" } }))
                .push(json!({ "message": { "content": "<think>Partial draft" } })),
        )
        .prevent_stray_requests();

    app.post("/benchmarks")
        .acting_as(&user)
        .form([("model", "ollama"), ("task", "median")])
        .await
        .assert_redirect();

    app.post("/benchmarks")
        .acting_as(&user)
        .form([("model", "ollama"), ("task", "median")])
        .await
        .assert_redirect();

    app.post("/benchmarks")
        .acting_as(&user)
        .form([("model", "ollama"), ("task", "median")])
        .await
        .assert_redirect();

    let runs = BenchmarkRun::query().order_by(BenchmarkRun::id).get().await?;
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[0].passed, 4);
    assert_eq!(runs[0].solution.as_deref(), Some(sql));

    assert_eq!(runs[1].passed, 0);
    assert_eq!(runs[1].solution.as_deref(), Some("SELECT '</think>'"));

    assert_eq!(runs[2].status, "failed");
    assert_eq!(runs[2].checks, 0);
    assert!(runs[2].solution.is_none());
    assert_eq!(
        runs[2].error.as_deref(),
        Some("The provider returned no final SQL query.")
    );

    http.assert_sent(|req| req.data()["options"]["num_predict"] == 4096);

    Ok(())
}

#[laravel::test(app = ollama_custom_url_app)]
async fn ollama_unavailable_provider_and_model_discovery_work(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let sql = find_task("revenue").unwrap().solution;

    let http = client::fake()
        .with(
            "http://localhost:11434/api/tags",
            json!({
                "models": [
                    { "name": "qwen3.8:27b-mlx" },
                    { "name": "inkling-2-mini:26b-a5b-nvfp4" },
                    { "name": "inkling-2-mini:26b-a5b-nvfp4" },
                ]
            }),
        )
        .with(
            "http://localhost:11434/api/chat",
            client::sequence()
                .push(json!({
                    "message": { "content": sql },
                    "prompt_eval_count": 12,
                    "eval_count": 7,
                }))
                .push(client::response().status(404).json(json!({ "error": "unknown model" }))),
        )
        .prevent_stray_requests();

    app.get("/providers/ollama/models")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!({
            "models": ["inkling-2-mini:26b-a5b-nvfp4", "qwen3.8:27b-mlx"],
            "error": null,
        }));

    app.post("/benchmarks")
        .acting_as(&user)
        .form([
            ("model", "ollama"),
            ("task", "revenue"),
            ("ollama_model", "inkling-2-mini:26b-a5b-nvfp4"),
        ])
        .await
        .assert_redirect();

    app.post("/benchmarks")
        .acting_as(&user)
        .form([
            ("model", "ollama"),
            ("task", "revenue"),
            ("ollama_model", "qwen3.8:27b-mlx"),
        ])
        .await
        .assert_redirect();

    let runs = BenchmarkRun::query().order_by(BenchmarkRun::id).get().await?;
    assert_eq!(runs[0].model_id, "inkling-2-mini:26b-a5b-nvfp4");
    assert_eq!(runs[0].passed, 4);
    assert_eq!(runs[0].input_tokens, Some(12));
    assert_eq!(runs[0].output_tokens, Some(7));

    assert_eq!(runs[1].status, "failed");
    assert_eq!(runs[1].checks, 0);
    assert!(runs[1].cost_usd.is_none());
    assert!(
        runs[1]
            .error
            .as_deref()
            .is_some_and(|e| e.contains("Ollama declined the request"))
    );

    http.assert_sent(|req| req.url().contains("/api/chat") && req.data()["model"] == "inkling-2-mini:26b-a5b-nvfp4");

    Ok(())
}

#[laravel::test(app = no_openrouter_app)]
async fn cloud_runs_require_verified_account_and_configured_key(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();

    app.post("/benchmarks")
        .form([("model", "gpt"), ("task", "revenue")])
        .await
        .assert_invalid_messages(&[("model", "Sign in with a verified account")]);

    let user = User::factory().create().await?;
    app.post("/benchmarks")
        .acting_as(&user)
        .form([("model", "gpt"), ("task", "revenue")])
        .await
        .assert_invalid_messages(&[("model", "Set BENCH_OPENROUTER_KEY")]);

    app.post("/benchmarks")
        .form([("model", "unknown"), ("task", "unknown")])
        .await
        .assert_invalid(&["model", "task"]);

    queue.assert_nothing_pushed();
    app.assert_database_count("benchmark_runs", 0).await;

    Ok(())
}

#[laravel::test]
async fn one_workspace_cannot_inspect_another_workspace_run(app: Application) -> laravel::Result<()> {
    let private = create!(BenchmarkRun::factory() {
        workspace: "private-workspace",
    })
    .await?;

    app.get(format!("/benchmarks/{}?workspace=personal", private.id))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn rankings_honor_workspace_task_period_and_sort_columns(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = User::factory().create().await?;
    let ws = format!("user-{}", user.id);

    create!(BenchmarkRun::factory() {
        workspace: &ws,
        model_key: "gpt",
        model_name: "GPT-4.1",
        model_id: "openai/gpt-4.1",
        provider: "OpenRouter",
        task: "revenue",
        status: "completed",
        passed: 2,
        checks: 4,
        latency_ms: Some(5000),
    })
    .await?;

    create!(BenchmarkRun::factory() {
        workspace: &ws,
        model_key: "gpt",
        model_name: "GPT-4.1",
        model_id: "openai/gpt-4.1",
        provider: "OpenRouter",
        task: "revenue",
        status: "completed",
        passed: 1,
        checks: 1,
        latency_ms: Some(5000),
    })
    .await?;

    create!(BenchmarkRun::factory() {
        workspace: &ws,
        model_key: "gpt",
        model_name: "GPT-4.1",
        model_id: "openai/gpt-4.1",
        provider: "OpenRouter",
        task: "revenue",
        status: "completed",
        passed: 0,
        checks: 4,
        latency_ms: Some(5000),
        created_at: laravel::now().minus(10.days()).timestamp(),
    })
    .await?;

    create!(BenchmarkRun::factory() {
        workspace: &ws,
        model_key: "claude",
        model_name: "Claude Sonnet 4",
        model_id: "anthropic/claude-sonnet-4",
        provider: "OpenRouter",
        task: "repeat",
        status: "completed",
        passed: 4,
        checks: 4,
        latency_ms: Some(1000),
    })
    .await?;

    app.get("/?view=leaderboard&task=revenue&days=7")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("ranking", 1)
        .equals("ranking.0.accuracy", 60.0);

    app.get("/?view=leaderboard&task=revenue&days=14")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("ranking.0.accuracy", |acc: f64| (acc - (300.0 / 9.0)).abs() < 0.01);

    app.get("/?view=leaderboard&sort=latency&dir=asc")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("ranking.0.model_name", "Claude Sonnet 4")
        .equals("ranking.1.model_name", "GPT-4.1");

    app.get("/?view=leaderboard&sort=latency&dir=desc")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("ranking.0.model_name", "GPT-4.1")
        .equals("ranking.1.model_name", "Claude Sonnet 4");

    app.get("/?view=leaderboard&sort=unknown")
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = local_app)]
async fn a_loopback_guest_can_queue_an_installed_model_in_local_development(app: Application) -> laravel::Result<()> {
    let queue: QueueFake = queue::fake();

    app.post("/benchmarks")
        .form([("model", "ollama"), ("task", "revenue")])
        .await
        .assert_redirect();

    let run = BenchmarkRun::query().first_or_fail().await?;
    assert_eq!(run.provider, "Ollama");
    assert_eq!(run.status, "queued");
    queue.assert_pushed_where::<EvaluateBenchmark>(|job| job.run_id == run.id);

    Ok(())
}

#[laravel::test(app = opencode_app)]
async fn opencode_free_models_score_sql_and_handle_quota_refusal(app: Application) -> laravel::Result<()> {
    let sql = find_task("revenue").unwrap().solution;
    let user = User::factory().create().await?;
    let http = client::fake().prevent_stray_requests();

    let events = [
        json!({ "type": "reasoning", "part": { "text": "internal reasoning" } }),
        json!({ "type": "text", "part": { "text": format!("```sql\n{sql}\n```") } }),
        json!({
            "type": "step_finish",
            "part": {
                "tokens": {
                    "input": 43,
                    "output": 20,
                    "reasoning": 5,
                    "cache": { "read": 2, "write": 1 },
                }
            }
        }),
    ]
    .into_iter()
    .map(|v| v.to_string())
    .collect::<Vec<_>>()
    .join("\n");

    let processes = process::fake()
        .with(
            "*bench-opencode-test*",
            process::sequence([
                process::result().output(events),
                process::result()
                    .output(r#"{"type":"error","error":{"status":429,"type":"provider.free-limit"}}"#)
                    .exit_code(1),
            ]),
        )
        .with(
            "*benchmark_sql.py*",
            serde_json::to_string(&json!([
                { "name": "Typical orders", "passed": true, "message": "Matched expected rows" },
                { "name": "Ties and repeated customers", "passed": true, "message": "Matched expected rows" },
                { "name": "Unpaid orders", "passed": true, "message": "Matched expected rows" },
                { "name": "Empty dataset", "passed": true, "message": "Matched expected rows" },
            ]))?,
        );

    app.post("/benchmarks")
        .acting_as(&user)
        .form([("model", "oc-mimo"), ("task", "revenue")])
        .await
        .assert_redirect();

    app.post("/benchmarks")
        .acting_as(&user)
        .form([("model", "oc-deepseek"), ("task", "revenue")])
        .await
        .assert_redirect();

    let runs = BenchmarkRun::query().order_by(BenchmarkRun::id).get().await?;
    assert_eq!(runs[0].provider, "OpenCode");
    assert_eq!(runs[0].model_id, "opencode/mimo-v2.6-flash-free");
    assert_eq!(runs[0].passed, 4);
    assert_eq!(runs[0].input_tokens, Some(46));
    assert_eq!(runs[0].output_tokens, Some(25));
    assert_eq!(runs[0].cost_usd, Some(0.0));
    assert_eq!(runs[0].solution.as_deref(), Some(sql));

    assert_eq!(runs[1].status, "failed");
    assert_eq!(runs[1].checks, 0);
    assert!(runs[1].cost_usd.is_none());
    assert!(
        runs[1]
            .error
            .as_deref()
            .is_some_and(|e| e.contains("OpenCode free quota is exhausted"))
    );

    processes.assert_ran_where(|inv| {
        inv.arguments().iter().any(|arg| arg == "opencode/mimo-v2.6-flash-free")
            && inv
                .arguments()
                .last()
                .is_some_and(|arg| arg.to_string_lossy().contains("CREATE TABLE orders"))
    });
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = omlx_app)]
async fn omlx_catalog_errors_refresh_and_guest_restrictions_work(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "http://localhost:8800/v1/models",
            client::sequence()
                .push(json!({ "data": [] }))
                .push(client::response().status(401).json(json!({})))
                .push(
                    client::response()
                        .status(404)
                        .header("content-type", "text/html")
                        .body("<html><body>Not Found</body></html>"),
                )
                .push(json!({ "data": [{ "id": "new-model", "model_type": "llm" }] })),
        )
        .with("http://localhost:8800/v1/chat/completions", client::failed_connection())
        .prevent_stray_requests();

    // Guest outside local dev is forbidden from discovering or launching oMLX...
    app.get("/providers/omlx/models").await.assert_forbidden();
    app.post("/benchmarks")
        .form([("model", "omlx"), ("task", "revenue")])
        .await
        .assert_invalid(&["model"]);
    http.assert_nothing_sent();

    let user = User::factory().create().await?;

    // Empty catalog...
    let empty = app.get("/providers/omlx/models").acting_as(&user).await;
    empty.assert_ok();
    assert!(empty.json()["error"].as_str().unwrap().contains("No chat models found"));

    // 401...
    let unauth = app.get("/providers/omlx/models").acting_as(&user).await;
    unauth.assert_ok();
    assert!(
        unauth.json()["error"]
            .as_str()
            .unwrap()
            .contains("Check BENCH_OMLX_KEY")
    );

    // Non-JSON HTML 404...
    let html = app.get("/providers/omlx/models").acting_as(&user).await;
    html.assert_ok();
    assert!(
        html.json()["error"]
            .as_str()
            .unwrap()
            .contains("returned a non-JSON response")
    );

    // Refresh succeeds...
    let refreshed = app.get("/providers/omlx/models").acting_as(&user).await;
    refreshed
        .assert_ok()
        .assert_json(json!({ "models": ["new-model"], "error": null }));

    // Unknown model rejected...
    app.post("/benchmarks")
        .acting_as(&user)
        .with_cookies_from(&refreshed)
        .form([("model", "omlx"), ("task", "revenue"), ("omlx_model", "unknown")])
        .await
        .assert_invalid(&["omlx_model"]);
    app.assert_database_count("benchmark_runs", 0).await;

    // Connection drop leaves inspectable failed run...
    app.post("/benchmarks")
        .acting_as(&user)
        .with_cookies_from(&refreshed)
        .form([("model", "omlx"), ("task", "revenue"), ("omlx_model", "new-model")])
        .await
        .assert_redirect();

    let run = BenchmarkRun::query().first_or_fail().await?;
    assert_eq!(run.status, "failed");
    assert_eq!(run.checks, 0);
    assert!(run.error.as_deref().unwrap().contains("Could not reach oMLX"));
    http.assert_not_sent(|req| req.header("authorization").is_some());
    http.assert_sent(|req| req.method() == Method::POST && req.data()["enable_thinking"] == false);

    Ok(())
}

#[laravel::test]
async fn failed_hook_marks_running_runs_without_overwriting_completed_runs(_app: Application) -> laravel::Result<()> {
    let run = create!(BenchmarkRun::factory() {
        status: "running",
    })
    .await?;

    let worker_error = laravel::Error::msg("worker crashed");
    EvaluateBenchmark { run_id: run.id }.failed(&worker_error).await?;

    let mut updated = BenchmarkRun::find_or_fail(run.id).await?;
    assert_eq!(updated.status, "failed");
    assert!(updated.error.as_deref().unwrap().contains("worker stopped"));

    update!(updated {
        status: "completed",
        error: None::<String>,
    })
    .await?;

    EvaluateBenchmark { run_id: run.id }.failed(&worker_error).await?;

    let final_run = BenchmarkRun::find_or_fail(run.id).await?;
    assert_eq!(final_run.status, "completed");
    assert!(final_run.error.is_none());

    Ok(())
}
