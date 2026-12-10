use app::actions::benchmarks::evaluate_swe;
use app::config::benchmarks::find_task;
use app::models::{BenchmarkRun, User};
use laravel::http::client;
use laravel::process;
use laravel::testing::prelude::*;

fn docker_app() -> Application {
    app::testing::configure()
        .with_env("BENCH_PYTHON_SANDBOX", "docker")
        .create()
}

fn native_app() -> Application {
    app::testing::configure()
        .with_env("BENCH_PYTHON_SANDBOX", "native")
        .create()
}

fn fake_swe_results(count: usize, passed: bool) -> String {
    let items: Vec<_> = (1..=count)
        .map(|i| {
            json!({
                "name": format!("case_{i}"),
                "passed": passed,
                "message": if passed { "Passed" } else { "AssertionError: expected equal values" },
            })
        })
        .collect();
    serde_json::to_string(&json!({ "results": items })).unwrap()
}

#[laravel::test(app = docker_app)]
async fn swe_reference_patches_are_applied_and_scored_in_docker_sandbox(app: Application) -> laravel::Result<()> {
    for task in ["swe_retry", "swe_cart", "swe_kanban"] {
        let cases = find_task(task).unwrap().cases;
        let processes = process::fake()
            .with("*docker*run*", process::result().output(fake_swe_results(cases, true)))
            .with("*docker*rm*", process::result());

        app.post("/benchmarks")
            .form([("model", "reference"), ("task", task)])
            .await
            .assert_redirect();

        processes.assert_ran_where(|inv| {
            let input = String::from_utf8_lossy(inv.input().unwrap_or_default());
            inv.arguments().iter().any(|a| a == "--network=none")
                && inv.arguments().iter().any(|a| a == "--read-only")
                && inv.arguments().iter().any(|a| a == "--memory=128m")
                && inv.arguments().iter().any(|a| a == "--cap-drop=ALL")
                && input.contains("--- a/")
                && input.contains("TestCase")
        });
    }

    let runs = BenchmarkRun::query().order_by(BenchmarkRun::id).get().await?;
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[0].status, "completed");
    assert_eq!(runs[0].passed, 5);
    assert_eq!(runs[1].status, "completed");
    assert_eq!(runs[1].passed, 4);
    assert_eq!(runs[2].status, "completed");
    assert_eq!(runs[2].passed, 6);

    Ok(())
}

#[laravel::test(app = docker_app)]
async fn swe_prompts_include_repo_without_leaking_hidden_tests(app: Application) -> laravel::Result<()> {
    let patch = find_task("swe_cart").unwrap().solution;
    let _processes = process::fake()
        .with("*docker*run*", process::result().output(fake_swe_results(4, true)))
        .with("*docker*rm*", process::result());
    let http = client::fake()
        .with(
            "*/api/chat",
            json!({ "message": { "content": format!("```diff\n{patch}\n```") } }),
        )
        .prevent_stray_requests();

    let user = User::factory().create().await?;
    app.post("/benchmarks")
        .acting_as(&user)
        .form([("model", "ollama"), ("task", "swe_cart")])
        .await
        .assert_redirect();

    let run = BenchmarkRun::query().first_or_fail().await?;
    assert_eq!(run.solution.as_deref(), Some(patch.trim()));

    http.assert_sent(|req| {
        let data = req.data();
        let sys = data["messages"][0]["content"].as_str().unwrap_or("");
        let usr = data["messages"][1]["content"].as_str().unwrap_or("");
        sys.contains("unified diff patch")
            && usr.contains("Issue:")
            && usr.contains("### cart.py")
            && usr.contains("class Item:")
            && !usr.contains("CartTests")
    });

    Ok(())
}

#[laravel::test(app = docker_app)]
async fn swe_failing_tests_unusable_patches_and_invalid_responses_are_handled(app: Application) -> laravel::Result<()> {
    // Failing hidden tests still complete with 0/4...
    {
        let _processes = process::fake()
            .with("*docker*run*", process::result().output(fake_swe_results(4, false)))
            .with("*docker*rm*", process::result());

        app.post("/benchmarks")
            .form([("model", "reference"), ("task", "swe_cart")])
            .await
            .assert_redirect();
    }

    // Unusable patch marks run failed...
    {
        let _processes = process::fake()
            .with(
                "*docker*run*",
                process::result().output(r#"{"error":"Patch context does not match the repository"}"#),
            )
            .with("*docker*rm*", process::result());

        app.post("/benchmarks")
            .form([("model", "reference"), ("task", "swe_cart")])
            .await
            .assert_redirect();
    }

    // Missing sandbox fails clearly...
    {
        let _processes = process::fake()
            .with("*docker*run*", process::result().exit_code(125))
            .with("*docker*rm*", process::result());

        app.post("/benchmarks")
            .form([("model", "reference"), ("task", "swe_retry")])
            .await
            .assert_redirect();
    }

    let runs = BenchmarkRun::query().order_by(BenchmarkRun::id).get().await?;
    assert_eq!(runs[0].status, "completed");
    assert_eq!(runs[0].passed, 0);
    assert_eq!(runs[0].checks, 4);

    assert_eq!(runs[1].status, "failed");
    assert_eq!(runs[1].checks, 0);
    assert_eq!(
        runs[1].error.as_deref(),
        Some("Patch context does not match the repository")
    );

    assert_eq!(runs[2].status, "failed");
    assert!(runs[2].error.as_deref().unwrap().contains("SWE sandbox unavailable"));

    // Invalid runner outputs & unknown task...
    for (output, expected) in [
        ("not json", "SWE sandbox returned an invalid response."),
        ("{}", "SWE sandbox returned no test results."),
        (r#"{"results":[]}"#, "The task defines no hidden tests."),
    ] {
        let _processes = process::fake()
            .with("*docker*run*", process::result().output(output))
            .with("*docker*rm*", process::result());
        let err = evaluate_swe("patch", "swe_cart").await.unwrap_err();
        assert_eq!(err.0, expected);
    }

    let unknown = evaluate_swe("patch", "revenue").await.unwrap_err();
    assert_eq!(unknown.0, "Unknown patch task.");

    Ok(())
}

#[cfg(target_os = "macos")]
#[laravel::test(app = native_app)]
async fn native_macos_sandbox_evaluates_every_reference_patch(_app: Application) -> laravel::Result<()> {
    for task in ["swe_retry", "swe_cart", "swe_kanban"] {
        let spec = find_task(task).unwrap();
        let results = evaluate_swe(spec.solution, task)
            .await
            .expect("native swe sandbox should evaluate reference patch");
        assert_eq!(results.len(), spec.cases, "task {task}");
        assert!(results.iter().all(|c| c.passed), "task {task} failed: {results:?}");
    }

    Ok(())
}
