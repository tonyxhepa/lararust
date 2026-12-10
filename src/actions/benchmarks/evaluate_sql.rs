use laravel::prelude::*;
use laravel::process::Process;
use serde_json::json;

use crate::actions::benchmarks::BenchmarkError;
use crate::config::benchmarks::{Benchmarks, find_task, schema};
use crate::models::CaseResult;

pub async fn evaluate_sql(
    query: &str,
    reference: &str,
    task_key: Option<&str>,
) -> Result<Vec<CaseResult>, BenchmarkError> {
    let app_config = laravel::config();
    let config = app_config.section::<Benchmarks>();
    let table = task_key.and_then(find_task).map(|task| task.table).unwrap_or("orders");
    let table_schema =
        schema(table).ok_or_else(|| BenchmarkError::new(format!("Unknown SQL schema table: {table}")))?;

    let payload = serde_json::to_string(&json!({
        "schema": table_schema,
        "table": table,
        "task": task_key,
        "reference": reference,
        "candidate": query,
    }))
    .map_err(|e| BenchmarkError::new(e.to_string()))?;

    let runner = laravel::config()
        .app
        .resource_path("benchmark_sql.py")
        .to_string_lossy()
        .into_owned();

    let result = Process::new([config.python.as_str(), "-I", "-B", runner.as_str()])
        .timeout(5.seconds())
        .input(payload)
        .run()
        .await
        .map_err(|_| {
            BenchmarkError::new("The SQL sandbox is unavailable. Check the configured Python 3.11+ executable.")
        })?;

    if !result.successful() {
        return Err(BenchmarkError::new(
            "The SQL sandbox is unavailable. Check the configured Python 3.11+ executable.",
        ));
    }

    serde_json::from_str::<Vec<CaseResult>>(&result.output())
        .map_err(|_| BenchmarkError::new("The SQL sandbox returned an invalid response."))
}
