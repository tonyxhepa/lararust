use std::collections::BTreeMap;

use laravel::prelude::*;
use laravel::process::{Process, ProcessTimedOut};
use laravel::str;
use serde_json::{Value, json};

use crate::actions::benchmarks::{BenchmarkError, truncate_chars};
use crate::config::benchmarks::{Benchmarks, TaskLanguage, find_task};
use crate::models::CaseResult;

pub async fn evaluate_swe(patch: &str, task_key: &str) -> Result<Vec<CaseResult>, BenchmarkError> {
    let task = find_task(task_key)
        .filter(|task| task.language == TaskLanguage::Swe)
        .ok_or_else(|| BenchmarkError::new("Unknown patch task."))?;

    let app_config = laravel::config();
    let config = app_config.section::<Benchmarks>();
    let native = config.use_native_python_sandbox();
    if native && !cfg!(target_os = "macos") {
        return Err(BenchmarkError::new("The native SWE sandbox requires macOS."));
    }

    let app = &app_config.app;
    let runner_path = app.resource_path("benchmark_swe.py");
    let runner_source = if native {
        String::new()
    } else {
        tokio::fs::read_to_string(&runner_path)
            .await
            .map_err(|_| BenchmarkError::new("SWE sandbox runner could not be loaded."))?
    };

    let repo: BTreeMap<&str, &str> = task.repo.iter().copied().collect();
    let payload = serde_json::to_string(&json!({
        "patch": patch,
        "repo": repo,
        "tests": task.tests.unwrap_or_default(),
    }))
    .map_err(|e| BenchmarkError::new(e.to_string()))?;

    let container_name = format!("bench-swe-{}", str::uuid7());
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

    let outcome = process
        .timeout((config.swe_timeout as i64).seconds())
        .input(payload)
        .run()
        .await;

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
            return Err(BenchmarkError::new("The SWE sandbox exceeded the time limit."));
        }
        Err(_) => {
            return Err(BenchmarkError::new(sandbox_unavailable_message(native)));
        }
    };

    if !result.successful() {
        return Err(BenchmarkError::new(sandbox_unavailable_message(native)));
    }

    let response: Value = serde_json::from_str(&result.output())
        .map_err(|_| BenchmarkError::new("SWE sandbox returned an invalid response."))?;
    let Some(object) = response.as_object() else {
        return Err(BenchmarkError::new("SWE sandbox returned an invalid response."));
    };

    if let Some(error_val) = object.get("error").filter(|value| !value.is_null()) {
        let message = error_val
            .as_str()
            .filter(|s| !s.is_empty())
            .map(|s| truncate_chars(s, 250))
            .unwrap_or_else(|| "The patch could not be applied.".to_owned());
        return Err(BenchmarkError::new(message));
    }

    let Some(raw_results) = object.get("results").and_then(Value::as_array) else {
        return Err(BenchmarkError::new("SWE sandbox returned no test results."));
    };

    let mut results = Vec::with_capacity(raw_results.len());
    for case in raw_results {
        let Some(case_obj) = case.as_object() else {
            return Err(BenchmarkError::new("SWE sandbox returned an invalid test result."));
        };
        let Some(name) = case_obj.get("name").and_then(Value::as_str) else {
            return Err(BenchmarkError::new("SWE sandbox returned an invalid test result."));
        };
        let Some(passed) = case_obj.get("passed").and_then(Value::as_bool) else {
            return Err(BenchmarkError::new("SWE sandbox returned an invalid test result."));
        };
        let message = case_obj
            .get("message")
            .and_then(Value::as_str)
            .map(|s| truncate_chars(s, 250))
            .unwrap_or_else(|| "No result message".to_owned());

        results.push(CaseResult {
            name: truncate_chars(name, 200),
            passed,
            message,
        });
    }

    if results.is_empty() {
        return Err(BenchmarkError::new("The task defines no hidden tests."));
    }

    Ok(results)
}

fn sandbox_unavailable_message(native: bool) -> &'static str {
    if native {
        "SWE sandbox unavailable. Check BENCH_PYTHON and macOS sandbox-exec."
    } else {
        "SWE sandbox unavailable. Start Docker and pull the configured BENCH_PYTHON_IMAGE (default: python:3.12-alpine)."
    }
}
