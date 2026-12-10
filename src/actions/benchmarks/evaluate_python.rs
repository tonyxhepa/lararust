use std::collections::HashMap;

use laravel::prelude::*;
use laravel::process::{Process, ProcessTimedOut};
use laravel::str;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::actions::benchmarks::BenchmarkError;
use crate::config::benchmarks::Benchmarks;
use crate::models::CaseResult;

#[derive(Deserialize)]
struct PythonFixtureCase {
    name: String,
    input: Value,
    expected: Value,
}

pub async fn evaluate_python(script: &str, task_key: &str) -> Result<Vec<CaseResult>, BenchmarkError> {
    let app_config = laravel::config();
    let config = app_config.section::<Benchmarks>();
    let native = config.use_native_python_sandbox();
    if native && !cfg!(target_os = "macos") {
        return Err(BenchmarkError::new("The native Python sandbox requires macOS."));
    }

    let app = &app_config.app;
    let fixtures_raw = tokio::fs::read_to_string(app.resource_path("benchmark_python_fixtures.json"))
        .await
        .map_err(|_| BenchmarkError::new("Python benchmark fixtures could not be loaded."))?;
    let mut all_fixtures: HashMap<String, Vec<PythonFixtureCase>> = serde_json::from_str(&fixtures_raw)
        .map_err(|_| BenchmarkError::new("Python benchmark fixtures are invalid JSON."))?;
    let cases = all_fixtures
        .remove(task_key)
        .ok_or_else(|| BenchmarkError::new("Unknown Python task."))?;

    let runner_path = app.resource_path("benchmark_python.py");
    let runner_source = if native {
        String::new()
    } else {
        tokio::fs::read_to_string(&runner_path)
            .await
            .map_err(|_| BenchmarkError::new("Python sandbox runner could not be loaded."))?
    };

    let mut results = Vec::with_capacity(cases.len());
    for case in cases {
        let container_name = format!("bench-python-{}", str::uuid7());
        let payload = serde_json::to_string(&json!({
            "candidate": script,
            "input": case.input,
        }))
        .map_err(|e| BenchmarkError::new(e.to_string()))?;

        let process = if native {
            Process::new([
                config.python.as_str(),
                "-I",
                "-B",
                &runner_path.to_string_lossy(),
                "--native",
            ])
        } else {
            Process::new([
                config.docker.as_str(),
                "run",
                "--rm",
                "--pull=never",
                "-i",
                "--name",
                container_name.as_str(),
                "--network=none",
                "--read-only",
                "--cap-drop=ALL",
                "--security-opt=no-new-privileges",
                "--pids-limit=16",
                "--memory=128m",
                "--memory-swap=128m",
                "--cpus=1",
                "--user=65534:65534",
                "--tmpfs=/tmp:rw,noexec,nosuid,size=8m",
                config.python_image.as_str(),
                "python",
                "-I",
                "-B",
                "-c",
                runner_source.as_str(),
            ])
        };

        let outcome = process.timeout(8.seconds()).input(payload).run().await;

        // A killed Docker client does not necessarily stop its container...
        if !native {
            let _ = Process::new([config.docker.as_str(), "rm", "-f", container_name.as_str()])
                .timeout(3.seconds())
                .run()
                .await;
        }

        let result = match outcome {
            Ok(result) => result,
            Err(error) if error.downcast_ref::<ProcessTimedOut>().is_some() => {
                results.push(CaseResult {
                    name: case.name,
                    passed: false,
                    message: "Python sandbox exceeded the time limit".into(),
                });
                continue;
            }
            Err(_) => {
                return Err(BenchmarkError::new(sandbox_unavailable_message(native)));
            }
        };

        if !result.successful() {
            return Err(BenchmarkError::new(sandbox_unavailable_message(native)));
        }

        let response: Value = serde_json::from_str(&result.output())
            .map_err(|_| BenchmarkError::new("Python sandbox returned an invalid response."))?;
        let Some(object) = response.as_object() else {
            return Err(BenchmarkError::new("Python sandbox returned an invalid response."));
        };

        let error_msg = object.get("error").and_then(Value::as_str);
        let has_output = object.contains_key("output");
        if !has_output && error_msg.is_none() {
            return Err(BenchmarkError::new("Python sandbox returned an invalid response."));
        }

        let passed = error_msg.is_none()
            && object
                .get("output")
                .is_some_and(|actual| json_matches(actual, &case.expected));

        let message = match error_msg {
            Some(err) => err.to_owned(),
            None if passed => "Matched expected output".to_owned(),
            None => "Output differs from expected result".to_owned(),
        };

        results.push(CaseResult {
            name: case.name,
            passed,
            message,
        });
    }

    Ok(results)
}

fn sandbox_unavailable_message(native: bool) -> &'static str {
    if native {
        "Python sandbox unavailable. Check BENCH_PYTHON and macOS sandbox-exec."
    } else {
        "Python sandbox unavailable. Start Docker and pull the configured BENCH_PYTHON_IMAGE (default: python:3.12-alpine)."
    }
}

fn json_matches(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::String(a), Value::String(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => match (a.as_i64(), b.as_i64()) {
            (Some(x), Some(y)) => x == y,
            (None, None) => match (a.as_u64(), b.as_u64()) {
                (Some(x), Some(y)) => x == y,
                (None, None) => a.as_f64() == b.as_f64(),
                _ => false,
            },
            _ => false,
        },
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| json_matches(x, y))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && b.iter().all(|(k, v)| a.get(k).is_some_and(|av| json_matches(av, v)))
        }
        _ => false,
    }
}
