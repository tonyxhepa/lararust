use std::time::Instant;

use laravel::db::Json;
use laravel::model::update;
use laravel::queue::{JobTimedOut, Queueable, job};

use crate::actions::benchmarks::{
    BenchmarkError, evaluate_python, evaluate_sql, evaluate_swe, generate_solution, truncate_chars,
};
use crate::config::benchmarks::{TaskLanguage, find_task};
use crate::models::{BenchmarkRun, CaseResult};

#[derive(Queueable)]
pub struct EvaluateBenchmark {
    pub run_id: u64,
}

#[job(tries = 1, timeout = 300.seconds())]
impl EvaluateBenchmark {
    pub async fn handle(self) -> laravel::Result<()> {
        let claimed = update!(BenchmarkRun::query()
            .filter(BenchmarkRun::id.eq(self.run_id) & BenchmarkRun::status.eq("queued")) {
            status: "running",
        })
        .await?;

        if claimed == 0 {
            return Ok(());
        }

        let mut run = BenchmarkRun::find_or_fail(self.run_id).await?;
        let start = Instant::now();

        let generated = match generate_solution(&run).await {
            Ok(generated) => generated,
            Err(failure) => {
                return mark_failed(&mut run, failure).await;
            }
        };

        update!(run {
            solution: Some(generated.solution),
            input_tokens: generated.input_tokens,
            output_tokens: generated.output_tokens,
            cost_usd: generated.cost_usd,
        })
        .await?;

        match evaluate_task(&run).await {
            Ok(results) => {
                let checks = results.len() as i32;
                let passed = results.iter().filter(|case| case.passed).count() as i32;
                let latency_ms = start.elapsed().as_millis().min(i32::MAX as u128) as i32;

                update!(run {
                    results: Some(Json(results)),
                    status: "completed",
                    checks: checks,
                    passed: passed,
                    latency_ms: Some(latency_ms),
                    error: None::<String>,
                })
                .await?;
            }
            Err(failure) => {
                mark_failed(&mut run, failure).await?;
            }
        }

        Ok(())
    }

    pub async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        let message = if error.is::<JobTimedOut>() {
            "The evaluation timed out before finishing. Check provider timeouts and restart the workers."
        } else {
            "The evaluation worker stopped before the run completed."
        };

        update!(BenchmarkRun::query().filter(
            BenchmarkRun::id.eq(self.run_id)
                & BenchmarkRun::status.is_in(["queued", "running"]),
        ) {
            status: "failed",
            error: Some(message),
        })
        .await?;

        Ok(())
    }
}

async fn mark_failed(run: &mut BenchmarkRun, failure: BenchmarkError) -> laravel::Result<()> {
    let message = if failure.0.is_empty() {
        "Evaluation failed.".to_owned()
    } else {
        truncate_chars(&failure.0, 250)
    };

    update!(run {
        status: "failed",
        error: Some(message),
    })
    .await?;

    Ok(())
}

async fn evaluate_task(run: &BenchmarkRun) -> Result<Vec<CaseResult>, BenchmarkError> {
    let task = find_task(&run.task).ok_or_else(|| BenchmarkError::new("Unknown benchmark task."))?;
    let solution = run.solution.as_deref().unwrap_or_default();

    match task.language {
        TaskLanguage::Python => evaluate_python(solution, task.key).await,
        TaskLanguage::Swe => evaluate_swe(solution, task.key).await,
        TaskLanguage::Sql => evaluate_sql(solution, task.solution, Some(task.key)).await,
    }
}
