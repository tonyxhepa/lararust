use laravel::db::{self, seeder, values};
use laravel::prelude::*;

use crate::config::benchmarks::{Benchmarks, tasks};
use crate::models::BenchmarkRun;

struct SeedRng(u64);

impl SeedRng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn int(&mut self, min: i64, max: i64) -> i64 {
        if max <= min {
            return min;
        }
        let span = (max - min + 1) as u64;
        min + (self.next_u64() % span) as i64
    }
}

#[seeder]
pub async fn benchmark_runs() -> laravel::Result<()> {
    let exists = BenchmarkRun::query()
        .filter(BenchmarkRun::workspace.eq("sample"))
        .exists()
        .await?;
    if exists {
        return Ok(());
    }

    let app_config = laravel::config();
    let config = app_config.section::<Benchmarks>();
    let models = config.model_map();
    let task_keys: Vec<&str> = tasks().iter().map(|t| t.key).collect();
    let qualities: &[(&str, i64)] = &[
        ("claude", 96),
        ("gpt", 92),
        ("gemini", 88),
        ("deepseek", 83),
        ("ollama", 76),
    ];

    let mut rng = SeedRng::new(103);
    let now = laravel::now();
    let today_start = now.start_of_day()?;
    let secs_since_midnight = now.timestamp().as_second() - today_start.timestamp().as_second();

    for day in (0..=29_i64).rev() {
        let volume = rng.int(3, 14) + (29 - day) / 3;
        let day_start = today_start.minus(day.days());
        let max_offset = if day == 0 { secs_since_midnight.max(0) } else { 86_399 };

        let mut rows = Vec::with_capacity(volume as usize);
        for _ in 0..volume {
            let &(key, quality) = &qualities[rng.int(0, (qualities.len() - 1) as i64) as usize];
            let Some(model) = models.get(key) else {
                continue;
            };
            let mut passed = 0_i32;
            for _ in 0..4 {
                if rng.int(1, 100) <= quality {
                    passed += 1;
                }
            }

            let offset = rng.int(0, max_offset);
            let date = day_start.plus(offset.seconds()).timestamp();
            let input = rng.int(250, 650) as i32;
            let output = rng.int(100, 1200) as i32;
            let latency_ms = rng.int(620, 4300) as i32;
            let cost_usd = (model.input * f64::from(input) + model.output * f64::from(output)) / 1_000_000.0;
            let task = task_keys[rng.int(0, (task_keys.len() - 1) as i64) as usize];

            rows.push(values! {
                workspace: "sample",
                model_key: key,
                model_name: model.name.clone(),
                model_id: model.id.clone(),
                provider: model.provider.clone(),
                task: task,
                status: "completed",
                checks: 4_i32,
                passed: passed,
                latency_ms: latency_ms,
                cost_usd: cost_usd,
                input_tokens: input,
                output_tokens: output,
                created_at: date,
                updated_at: date,
            });
        }

        if !rows.is_empty() {
            db::table("benchmark_runs").insert(rows).await?;
        }
    }

    Ok(())
}
