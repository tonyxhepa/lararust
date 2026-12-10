use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseResult {
    pub name: String,
    pub passed: bool,
    pub message: String,
}

#[model]
pub struct BenchmarkRun {
    pub id: u64,
    pub workspace: String,
    pub model_key: String,
    pub model_name: String,
    pub model_id: String,
    pub provider: String,
    pub task: String,
    #[default]
    pub status: String,
    #[default]
    pub passed: i32,
    #[default]
    pub checks: i32,
    pub latency_ms: Option<i32>,
    pub input_tokens: Option<i32>,
    pub output_tokens: Option<i32>,
    pub cost_usd: Option<f64>,
    pub solution: Option<String>,
    pub results: Option<Json<Vec<CaseResult>>>,
    pub error: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(BenchmarkRun)]
pub struct BenchmarkRunFactory;

impl BenchmarkRunFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<BenchmarkRun> {
        create!(BenchmarkRun {
            workspace: str::uuid7().to_string(),
            model_key: "reference",
            model_name: "Reference SQL",
            model_id: "reference-sql-v1",
            provider: "Built-in",
            task: "revenue",
            status: "queued",
        })
    }
}
