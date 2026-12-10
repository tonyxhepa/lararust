use app::actions::benchmarks::generate_solution;
use app::config::benchmarks::find_task;
use app::models::{BenchmarkRun, User};
use laravel::http::{Method, client};
use laravel::model::create;
use laravel::testing::prelude::*;

fn mtplx_local_app() -> Application {
    app::testing::configure()
        .with_env("BENCH_ALLOW_LOCAL_GUEST", "true")
        .with_env("BENCH_MTPLX_URL", "http://localhost:8801/v1/")
        .with_env("BENCH_MTPLX_KEY", "local-test-key")
        .create()
}

fn mtplx_no_key_app() -> Application {
    app::testing::configure()
        .with_env("BENCH_MTPLX_URL", "http://localhost:8801")
        .with_env("BENCH_MTPLX_KEY", "")
        .create()
}

#[laravel::test(app = mtplx_local_app)]
async fn a_local_guest_can_score_an_installed_mtplx_model(app: Application) -> laravel::Result<()> {
    let sql = find_task("occupancy").unwrap().solution;
    let http = client::fake()
        .with(
            "http://localhost:8801/v1/models",
            json!({
                "data": [
                    { "id": "embedding", "model_type": "embedding" },
                    { "id": "first", "model_type": "vlm" },
                    { "id": "local/qwen", "model_type": "llm" },
                ]
            }),
        )
        .with(
            "http://localhost:8801/v1/chat/completions",
            json!({
                "choices": [{ "message": { "reasoning_content": "draft", "content": sql } }],
                "usage": { "prompt_tokens": 85, "completion_tokens": 120 },
            }),
        )
        .prevent_stray_requests();

    let catalog = app.get("/providers/mtplx/models").await;
    catalog
        .assert_ok()
        .assert_json(json!({ "models": ["first", "local/qwen"], "error": null }));

    app.post("/benchmarks")
        .with_cookies_from(&catalog)
        .form([("model", "mtplx"), ("task", "occupancy"), ("mtplx_model", "local/qwen")])
        .await
        .assert_redirect();

    let run = BenchmarkRun::query().first_or_fail().await?;
    assert_eq!(run.provider, "MTPLX");
    assert_eq!(run.model_name, "local/qwen");
    assert_eq!(run.model_id, "local/qwen");
    assert_eq!(run.passed, 4);
    assert_eq!(run.checks, 4);
    assert_eq!(run.input_tokens, Some(85));
    assert_eq!(run.output_tokens, Some(120));
    assert_eq!(run.cost_usd, Some(0.0));

    http.assert_sent(|req| req.method() == Method::GET && req.has_header("authorization", "Bearer local-test-key"));
    http.assert_sent(|req| {
        req.method() == Method::POST
            && req.data()["model"] == "local/qwen"
            && req.data()["stream"] == false
            && req.data()["chat_template_kwargs"]["enable_thinking"] == false
            && req.data()["max_tokens"] == 4096
            && req.has_header("authorization", "Bearer local-test-key")
            && req.data()["messages"][1]["content"]
                .as_str()
                .is_some_and(|s| s.contains("CREATE TABLE bookings"))
    });

    Ok(())
}

#[laravel::test(app = mtplx_no_key_app)]
async fn mtplx_catalog_errors_and_guest_restrictions_work(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "http://localhost:8801/v1/models",
            client::sequence()
                .push(json!({ "data": [] }))
                .push(client::response().status(401).json(json!({})))
                .push(
                    client::response()
                        .status(404)
                        .header("content-type", "text/html")
                        .body("<html><body>Not Found</body></html>"),
                )
                .push(json!({ "data": [{ "id": "new-model" }] })),
        )
        .with("http://localhost:8801/v1/chat/completions", client::failed_connection())
        .prevent_stray_requests();

    app.get("/providers/mtplx/models").await.assert_forbidden();
    app.post("/benchmarks")
        .form([("model", "mtplx"), ("task", "revenue")])
        .await
        .assert_invalid(&["model"]);
    http.assert_nothing_sent();

    let user = User::factory().create().await?;

    let empty = app.get("/providers/mtplx/models").acting_as(&user).await;
    empty.assert_ok();
    assert!(empty.json()["error"].as_str().unwrap().contains("No chat models found"));

    let unauth = app.get("/providers/mtplx/models").acting_as(&user).await;
    unauth.assert_ok();
    assert!(
        unauth.json()["error"]
            .as_str()
            .unwrap()
            .contains("Check BENCH_MTPLX_KEY")
    );

    let html = app.get("/providers/mtplx/models").acting_as(&user).await;
    html.assert_ok();
    assert!(
        html.json()["error"]
            .as_str()
            .unwrap()
            .contains("returned a non-JSON response")
    );

    let refreshed = app.get("/providers/mtplx/models").acting_as(&user).await;
    refreshed
        .assert_ok()
        .assert_json(json!({ "models": ["new-model"], "error": null }));

    app.post("/benchmarks")
        .acting_as(&user)
        .with_cookies_from(&refreshed)
        .form([("model", "mtplx"), ("task", "revenue"), ("mtplx_model", "new-model")])
        .await
        .assert_redirect();

    let run = BenchmarkRun::query().first_or_fail().await?;
    assert_eq!(run.status, "failed");
    assert!(run.error.as_deref().unwrap().contains("Could not reach MTPLX"));
    http.assert_not_sent(|req| req.header("authorization").is_some());

    Ok(())
}

#[laravel::test(app = mtplx_no_key_app)]
async fn mtplx_generates_python_using_the_task_contract(_app: Application) -> laravel::Result<()> {
    let script = find_task("py_schedule").unwrap().solution;
    let http = client::fake()
        .with(
            "http://localhost:8801/v1/chat/completions",
            json!({
                "choices": [{ "message": { "content": script } }],
                "usage": { "prompt_tokens": 20, "completion_tokens": 40 },
            }),
        )
        .prevent_stray_requests();

    let run = create!(BenchmarkRun::factory() {
        provider: "MTPLX",
        model_key: "mtplx",
        model_id: "local/qwen",
        model_name: "local/qwen",
        task: "py_schedule",
    })
    .await?;

    let generated = generate_solution(&run).await.expect("should generate python");
    assert_eq!(generated.solution, script.trim());
    assert_eq!(generated.input_tokens, Some(20));
    assert_eq!(generated.output_tokens, Some(40));
    assert_eq!(generated.cost_usd, Some(0.0));

    http.assert_sent(|req| {
        req.data()["messages"][0]["content"]
            .as_str()
            .is_some_and(|s| s.contains("Python 3 script"))
    });

    Ok(())
}
