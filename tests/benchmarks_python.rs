use app::actions::benchmarks::evaluate_python;
use app::config::benchmarks::find_task;
use app::models::BenchmarkRun;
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

#[laravel::test(app = docker_app)]
async fn python_docker_sandbox_enforces_isolation_and_handles_timeouts(app: Application) -> laravel::Result<()> {
    let processes = process::fake()
        .with(
            "*docker*run*",
            process::sequence([
                process::result().output(r#"{"output":[]}"#),
                process::result().timed_out(),
                process::result().output(r#"{"error":"ZeroDivisionError"}"#),
                process::result().output(r#"{"output":[]}"#),
                process::result().output(r#"{"output":[]}"#),
                process::result().output(r#"{"output":[]}"#),
            ]),
        )
        .with("*docker*rm*", process::result());

    app.post("/benchmarks")
        .form([("model", "reference"), ("task", "py_schedule")])
        .await
        .assert_redirect();

    let run = BenchmarkRun::query().first_or_fail().await?;
    assert_eq!(run.status, "completed");
    assert_eq!(run.checks, 6);
    let results = run.results.unwrap().0;
    assert!(!results[1].passed);
    assert_eq!(results[1].message, "Python sandbox exceeded the time limit");
    assert_eq!(results[2].message, "ZeroDivisionError");

    processes.assert_ran_where(|inv| {
        inv.arguments().iter().any(|a| a == "--network=none")
            && inv.arguments().iter().any(|a| a == "--read-only")
            && inv.arguments().iter().any(|a| a == "--memory=128m")
            && inv.arguments().iter().any(|a| a == "--cap-drop=ALL")
    });

    Ok(())
}

#[cfg(target_os = "macos")]
#[laravel::test(app = native_app)]
async fn native_macos_sandbox_evaluates_all_reference_python_solutions(_app: Application) -> laravel::Result<()> {
    for task in ["py_schedule", "py_intervals", "py_ledger"] {
        let spec = find_task(task).unwrap();
        let results = evaluate_python(spec.solution, task)
            .await
            .expect("native python sandbox should evaluate reference");
        assert_eq!(results.len(), spec.cases, "task {task}");
        assert!(results.iter().all(|c| c.passed), "task {task} failed: {results:?}");
    }

    Ok(())
}
