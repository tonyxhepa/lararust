use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::auth::Auth;
use laravel::config::Section;
use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::str;
use laravel::time::Timestamp;
use laravel::validation::{InvalidInput, ValidRequest, invalid};
use serde::Serialize;

use crate::config::benchmarks::{Benchmarks, TaskSummary, find_task, sorted_tasks};
use crate::jobs::EvaluateBenchmark;
use crate::models::{BenchmarkRun, CaseResult, User};

const SECTIONS: &[(&str, &str)] = &[
    ("overview", "Overview"),
    ("leaderboard", "Leaderboard"),
    ("runs", "Benchmark runs"),
    ("tasks", "Task library"),
    ("providers", "Providers"),
];

const SORT_COLUMNS: &[&str] = &["model", "runs", "latency", "cost", "accuracy"];

#[laravel::query]
pub struct BenchmarkFilters {
    pub view: Option<String>,
    pub workspace: Option<String>,
    pub days: Option<i64>,
    pub sort: Option<String>,
    pub dir: Option<String>,
    pub task: Option<String>,
    pub search: Option<String>,
    pub detail: Option<u64>,
}

#[laravel::query]
pub struct InspectQuery {
    pub workspace: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct LaunchBenchmark {
    #[validate(required)]
    pub model: String,
    #[validate(required)]
    pub task: String,
    pub ollama_model: Option<String>,
    pub omlx_model: Option<String>,
    pub mtplx_model: Option<String>,
}

#[derive(db::FromRow)]
struct PeriodRow {
    model_key: String,
    model_id: String,
    model_name: String,
    provider: String,
    status: String,
    passed: i32,
    checks: i32,
    latency_ms: Option<i32>,
    cost_usd: Option<f64>,
    created_at: Timestamp,
}

#[derive(Serialize)]
struct DailyPoint {
    label: String,
    runs: usize,
    accuracy: f64,
    latency: f64,
    cost: f64,
}

#[derive(Serialize)]
struct TotalsDto {
    runs: usize,
    passed: i64,
    checks: i64,
    latency: Option<f64>,
    cost: f64,
    priced: usize,
    models: usize,
}

#[derive(Serialize)]
struct RankingEntry {
    model_key: String,
    model_id: String,
    model_name: String,
    provider: String,
    family: String,
    runs: usize,
    accuracy: f64,
    latency: f64,
    cost: f64,
    priced: usize,
}

#[derive(Serialize)]
pub struct BenchmarkRunDto {
    pub id: u64,
    pub workspace: String,
    pub model_key: String,
    pub model_name: String,
    pub model_id: String,
    pub provider: String,
    pub task: String,
    pub status: String,
    pub passed: i32,
    pub checks: i32,
    pub latency_ms: Option<i32>,
    pub input_tokens: Option<i32>,
    pub output_tokens: Option<i32>,
    pub cost_usd: Option<f64>,
    pub solution: Option<String>,
    pub results: Option<Vec<CaseResult>>,
    pub error: Option<String>,
    pub created_at_display: String,
}

impl From<BenchmarkRun> for BenchmarkRunDto {
    fn from(run: BenchmarkRun) -> Self {
        Self {
            id: run.id,
            workspace: run.workspace,
            model_key: run.model_key,
            model_name: run.model_name,
            model_id: run.model_id,
            provider: run.provider,
            task: run.task,
            status: run.status,
            passed: run.passed,
            checks: run.checks,
            latency_ms: run.latency_ms,
            input_tokens: run.input_tokens,
            output_tokens: run.output_tokens,
            cost_usd: run.cost_usd,
            solution: run.solution,
            results: run.results.map(|json| json.0),
            error: run.error,
            created_at_display: run.created_at.format("%b %-d, %H:%M"),
        }
    }
}

#[derive(Serialize)]
struct RunsPageDto {
    data: Vec<BenchmarkRunDto>,
    current_page: u64,
    last_page: u64,
    total: u64,
    links: Vec<PaginationLinkDto>,
}

#[derive(Serialize)]
struct PaginationLinkDto {
    url: Option<String>,
    label: String,
    active: bool,
}

#[derive(Serialize)]
struct ProviderCardDto {
    name: &'static str,
    icon: &'static str,
    kind: &'static str,
    status: &'static str,
    description: &'static str,
    models: Vec<String>,
}

pub fn personal_workspace(user: Option<&User>, session: &Session) -> String {
    if let Some(user) = user {
        return format!("user-{}", user.id);
    }

    let guest_id = session.get::<String>("bench_guest").unwrap_or_else(|| {
        let generated = str::uuid7().to_string();
        session.put("bench_guest", &generated);
        generated
    });

    format!("guest-{guest_id}")
}

pub async fn resolve_workspace(source: &str, personal: &str) -> laravel::Result<String> {
    if source == "sample" {
        return Ok("sample".to_owned());
    }
    if source == "auto" {
        let has_personal = BenchmarkRun::query()
            .filter(BenchmarkRun::workspace.eq(personal))
            .exists()
            .await?;
        if !has_personal {
            return Ok("sample".to_owned());
        }
    }

    Ok(personal.to_owned())
}

pub fn can_use_provider(provider: &str, user: Option<&User>, request: &Request) -> bool {
    if provider == "Built-in" || user.is_some_and(User::is_verified) {
        return true;
    }

    let app_config = laravel::config();
    let allow_local = app_config.app.env.is_local() || app_config.section::<Benchmarks>().allow_local_guest;

    matches!(provider, "Ollama" | "oMLX" | "MTPLX" | "OpenCode") && allow_local && request.ip().is_loopback()
}

pub async fn dashboard(
    auth: Auth<User>,
    session: Session,
    query: Query<BenchmarkFilters>,
    config: Section<Benchmarks>,
    request: Request,
) -> laravel::Result<Page> {
    index(auth, session, query, config, request).await
}

#[laravel::auth::page(home)]
pub async fn index(
    auth: Auth<User>,
    session: Session,
    Query(filters): Query<BenchmarkFilters>,
    config: Section<Benchmarks>,
    request: Request,
) -> laravel::Result<Page> {
    let section_key = filters.view.as_deref().unwrap_or("overview");
    let (current, section_name) = match SECTIONS.iter().find(|&&(key, _)| key == section_key) {
        Some(&(key, name)) => (key, name),
        None if filters.view.is_some() => return Err(laravel::abort(404)),
        None => ("overview", "Overview"),
    };

    let sort_by = match filters.sort.as_deref() {
        None => "accuracy",
        Some(col) if SORT_COLUMNS.contains(&col) => col,
        Some(_) => return Err(laravel::abort(404)),
    };
    let sort_dir = match filters.dir.as_deref() {
        Some("asc") => "asc",
        _ => "desc",
    };

    let source = match filters.workspace.as_deref() {
        Some("sample") => "sample",
        Some("personal") => "personal",
        _ => "auto",
    };
    let days: i64 = match filters.days {
        Some(14) => 14,
        Some(30) => 30,
        _ => 7,
    };
    let task_filter = filters
        .task
        .as_deref()
        .filter(|key| find_task(key).is_some())
        .unwrap_or("");
    let search = filters.search.as_deref().unwrap_or("").trim();

    let user = auth.user().await?;
    let personal = personal_workspace(user.as_ref(), &session);
    let workspace = resolve_workspace(source, &personal).await?;
    let sample = workspace == "sample";

    let anchor = if sample {
        let latest: Option<Timestamp> = BenchmarkRun::query()
            .filter(BenchmarkRun::workspace.eq("sample"))
            .max(BenchmarkRun::created_at)
            .await?;
        latest.and_then(|ts| ts.in_tz("UTC").ok()).unwrap_or_else(laravel::now)
    } else {
        laravel::now()
    };

    let start = anchor.start_of_day()?.minus((days - 1).days());
    let start_ts = start.timestamp();

    let period_rows: Vec<PeriodRow> = db::table("benchmark_runs")
        .select([
            "model_key",
            "model_id",
            "model_name",
            "provider",
            "status",
            "passed",
            "checks",
            "latency_ms",
            "cost_usd",
            "created_at",
        ])
        .filter(col("workspace").eq(&workspace) & col("created_at").ge(start_ts))
        .when(!task_filter.is_empty(), |query| {
            query.filter(col("task").eq(task_filter))
        })
        .get()
        .await?;

    let mut daily_buckets: HashMap<String, DailyBucket> = HashMap::new();
    let mut total_passed = 0_i64;
    let mut total_checks = 0_i64;
    let mut latency_sum = 0_i64;
    let mut latency_count = 0_usize;
    let mut cost_sum = 0.0_f64;
    let mut priced_count = 0_usize;
    let mut distinct_models: HashSet<String> = HashSet::new();

    let model_list = config.models();
    let model_families: HashMap<&str, &str> = model_list.iter().map(|m| (m.key.as_str(), m.family.as_str())).collect();

    let mut rank_buckets: HashMap<(String, String, String, String), RankBucket> = HashMap::new();

    for row in &period_rows {
        let day_key = row.created_at.format("%Y-%m-%d");
        let bucket = daily_buckets.entry(day_key).or_default();
        bucket.runs += 1;
        bucket.passed += i64::from(row.passed);
        bucket.checks += i64::from(row.checks);
        if let Some(ms) = row.latency_ms {
            bucket.latency_sum += f64::from(ms);
            bucket.latency_count += 1;
            latency_sum += i64::from(ms);
            latency_count += 1;
        }
        if let Some(cost) = row.cost_usd {
            bucket.cost += cost;
            cost_sum += cost;
            priced_count += 1;
        }

        total_passed += i64::from(row.passed);
        total_checks += i64::from(row.checks);
        distinct_models.insert(row.model_id.clone());

        if row.status == "completed" && row.provider != "Built-in" {
            let entry = rank_buckets
                .entry((
                    row.model_key.clone(),
                    row.model_id.clone(),
                    row.model_name.clone(),
                    row.provider.clone(),
                ))
                .or_default();
            entry.runs += 1;
            entry.passed += i64::from(row.passed);
            entry.checks += i64::from(row.checks);
            if let Some(ms) = row.latency_ms {
                entry.latency_sum += f64::from(ms);
                entry.latency_count += 1;
            }
            if let Some(cost) = row.cost_usd {
                entry.cost += cost;
                entry.priced += 1;
            }
        }
    }

    let mut series = Vec::with_capacity(days as usize);
    for day in 0..days {
        let date = start.plus(day.days());
        let key = date.format("%Y-%m-%d");
        let label = date.format("%b %-d");
        let bucket = daily_buckets.get(&key);
        series.push(DailyPoint {
            label,
            runs: bucket.map_or(0, |b| b.runs),
            accuracy: bucket.map_or(0.0, |b| {
                if b.checks > 0 {
                    (b.passed as f64 / b.checks as f64) * 100.0
                } else {
                    0.0
                }
            }),
            latency: bucket.map_or(0.0, |b| {
                if b.latency_count > 0 {
                    b.latency_sum / b.latency_count as f64
                } else {
                    0.0
                }
            }),
            cost: bucket.map_or(0.0, |b| b.cost),
        });
    }

    let totals = TotalsDto {
        runs: period_rows.len(),
        passed: total_passed,
        checks: total_checks,
        latency: (latency_count > 0).then(|| latency_sum as f64 / latency_count as f64),
        cost: cost_sum,
        priced: priced_count,
        models: distinct_models.len(),
    };

    let mut ranking: Vec<RankingEntry> = rank_buckets
        .into_iter()
        .map(|((model_key, model_id, model_name, provider), bucket)| {
            let family = model_families
                .get(model_key.as_str())
                .copied()
                .unwrap_or(provider.as_str())
                .to_owned();
            let accuracy = if bucket.checks > 0 {
                100.0 * bucket.passed as f64 / bucket.checks as f64
            } else {
                0.0
            };
            let latency = if bucket.latency_count > 0 {
                bucket.latency_sum / bucket.latency_count as f64
            } else {
                0.0
            };
            RankingEntry {
                model_key,
                model_id,
                model_name,
                provider,
                family,
                runs: bucket.runs,
                accuracy,
                latency,
                cost: bucket.cost,
                priced: bucket.priced,
            }
        })
        .collect();

    sort_ranking(&mut ranking, sort_by, sort_dir);

    let runs_query = BenchmarkRun::query()
        .filter(BenchmarkRun::workspace.eq(&workspace) & BenchmarkRun::created_at.ge(start_ts))
        .when(!task_filter.is_empty(), |query| {
            query.filter(BenchmarkRun::task.eq(task_filter))
        })
        .when(!search.is_empty(), |query| {
            query.filter(BenchmarkRun::model_name.contains(search))
        })
        .order_by(BenchmarkRun::created_at.desc())
        .order_by(BenchmarkRun::id.desc());

    let runs_page = if current == "runs" {
        let paginator = runs_query.paginate(12).await?.with_query_string();
        let meta = serde_json::to_value(&paginator)?;
        let links = meta
            .get("links")
            .and_then(|v| v.as_array())
            .map(|items| {
                items
                    .iter()
                    .map(|item| PaginationLinkDto {
                        url: item.get("url").and_then(|v| v.as_str()).map(ToOwned::to_owned),
                        label: item
                            .get("label")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_owned(),
                        active: item.get("active").and_then(|v| v.as_bool()).unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let current_page = paginator.current_page();
        let last_page = paginator.last_page();
        let total = paginator.total();
        let data = paginator.into_items().into_iter().map(BenchmarkRunDto::from).collect();
        RunsPageDto {
            data,
            current_page,
            last_page,
            total,
            links,
        }
    } else {
        let items: Vec<BenchmarkRunDto> = runs_query
            .limit(5)
            .get()
            .await?
            .into_iter()
            .map(BenchmarkRunDto::from)
            .collect();
        let count = items.len() as u64;
        RunsPageDto {
            data: items,
            current_page: 1,
            last_page: 1,
            total: count,
            links: Vec::new(),
        }
    };

    let detail = if let Some(detail_id) = filters.detail {
        BenchmarkRun::query()
            .filter(BenchmarkRun::workspace.eq(&workspace) & BenchmarkRun::id.eq(detail_id))
            .first()
            .await?
            .map(BenchmarkRunDto::from)
    } else {
        None
    };

    let pending = !sample
        && BenchmarkRun::query()
            .filter(BenchmarkRun::workspace.eq(&workspace) & BenchmarkRun::status.is_in(["queued", "running"]))
            .exists()
            .await?;

    let tasks: Vec<TaskSummary> = sorted_tasks().into_iter().map(TaskSummary::from).collect();

    let can_use_providers: BTreeMap<&'static str, bool> =
        ["OpenRouter", "OpenCode", "Ollama", "oMLX", "MTPLX", "Built-in"]
            .into_iter()
            .map(|provider| (provider, can_use_provider(provider, user.as_ref(), &request)))
            .collect();

    let openrouter_status = if config.openrouter_key().is_some() {
        "Key configured"
    } else {
        "Key required"
    };
    let providers = vec![
        ProviderCardDto {
            name: "OpenRouter",
            icon: "cloud",
            kind: "Cloud",
            status: openrouter_status,
            description: "Routes evaluations to Claude, GPT, Gemini, and DeepSeek. Set BENCH_OPENROUTER_KEY in the server environment.",
            models: models_for_provider(&model_list, "OpenRouter"),
        },
        ProviderCardDto {
            name: "OpenCode",
            icon: "command-line",
            kind: "Cloud",
            status: "Free tier",
            description: "Runs free models through the official OpenCode CLI. Shared provider limits apply. Configure the CLI path with BENCH_OPENCODE_BINARY.",
            models: models_for_provider(&model_list, "OpenCode"),
        },
        ProviderCardDto {
            name: "Ollama",
            icon: "cpu-chip",
            kind: "Local",
            status: "Local endpoint",
            description: "Runs a downloaded model on your own hardware. Start Ollama and choose any installed model in the new benchmark dialog.",
            models: models_for_provider(&model_list, "Ollama"),
        },
        ProviderCardDto {
            name: "oMLX",
            icon: "cpu-chip",
            kind: "Local",
            status: "Local endpoint",
            description: "Choose a chat model served by oMLX on your Mac. Set BENCH_OMLX_URL to its API address and BENCH_OMLX_KEY if it requires a key.",
            models: models_for_provider(&model_list, "oMLX"),
        },
        ProviderCardDto {
            name: "MTPLX",
            icon: "cpu-chip",
            kind: "Local",
            status: "Local endpoint",
            description: "Choose a chat model served by MTPLX on your Mac. Set BENCH_MTPLX_URL to its API address and BENCH_MTPLX_KEY if it requires a key.",
            models: models_for_provider(&model_list, "MTPLX"),
        },
        ProviderCardDto {
            name: "Built-in",
            icon: "code-bracket",
            kind: "Reference",
            status: "Available",
            description: "Executes a known solution against the same four fixtures. Use it to verify the evaluation pipeline.",
            models: models_for_provider(&model_list, "Built-in"),
        },
    ];

    let default_ollama_model = config.ollama_model.clone();

    Ok(inertia::render(
        "Benchmarks",
        props! {
            current => current,
            sectionName => section_name,
            source => source,
            sample => sample,
            days => days,
            taskFilter => task_filter,
            search => search,
            sortBy => sort_by,
            sortDir => sort_dir,
            models => model_list,
            tasks => tasks,
            providers => providers,
            canUseProviders => can_use_providers,
            defaultOllamaModel => default_ollama_model,
            series => series,
            ranking => ranking,
            totals => totals,
            runs => runs_page,
            detail => detail,
            pending => pending,
        },
    ))
}

pub async fn show(
    Params(id): Params<u64>,
    auth: Auth<User>,
    session: Session,
    Query(query): Query<InspectQuery>,
) -> laravel::Result<Json<BenchmarkRunDto>> {
    let user = auth.user().await?;
    let source = match query.workspace.as_deref() {
        Some("sample") => "sample",
        Some("personal") => "personal",
        _ => "auto",
    };
    let personal = personal_workspace(user.as_ref(), &session);
    let workspace = resolve_workspace(source, &personal).await?;

    let run = BenchmarkRun::query()
        .filter(BenchmarkRun::workspace.eq(&workspace) & BenchmarkRun::id.eq(id))
        .first_or_fail()
        .await?;

    Ok(Json(BenchmarkRunDto::from(run)))
}

pub async fn store(
    auth: Auth<User>,
    session: Session,
    config: Section<Benchmarks>,
    form: ValidRequest<LaunchBenchmark>,
) -> laravel::Result<Redirect> {
    let mut errors = InvalidInput::new();
    let model_spec = config.model(&form.model);
    if model_spec.is_none() {
        errors.add("model", "The selected model is invalid.");
    }
    if find_task(&form.task).is_none() {
        errors.add("task", "The selected task is invalid.");
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let mut model = model_spec.unwrap();
    let user = auth.user().await?;

    if model.provider == "Ollama" {
        let selected = form
            .ollama_model
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&config.ollama_model);
        let known: Vec<String> = session.get("bench_ollama_models").unwrap_or_default();
        if !known.is_empty() && !known.iter().any(|item| item == selected) {
            invalid!(ollama_model => "Select one of the installed Ollama models.");
        }
        model.id = selected.to_owned();
        model.name = selected.to_owned();
    }

    if !can_use_provider(&model.provider, user.as_ref(), form.request()) {
        invalid!(model => "Sign in with a verified account to run a local or cloud model.");
    }

    if model.provider == "oMLX" {
        let known: Vec<String> = session.get("bench_omlx_models").unwrap_or_default();
        let selected = form.omlx_model.as_deref().map(str::trim).unwrap_or("");
        if selected.is_empty() || !known.iter().any(|item| item == selected) {
            invalid!(omlx_model => "Select an available oMLX chat model.");
        }
        model.id = selected.to_owned();
        model.name = selected.to_owned();
    }

    if model.provider == "MTPLX" {
        let known: Vec<String> = session.get("bench_mtplx_models").unwrap_or_default();
        let selected = form.mtplx_model.as_deref().map(str::trim).unwrap_or("");
        if selected.is_empty() || !known.iter().any(|item| item == selected) {
            invalid!(mtplx_model => "Select an available MTPLX chat model.");
        }
        model.id = selected.to_owned();
        model.name = selected.to_owned();
    }

    if model.provider == "OpenRouter" && config.openrouter_key().is_none() {
        invalid!(model => "Set BENCH_OPENROUTER_KEY on the server to enable cloud evaluations.");
    }

    let limit_key = match &user {
        Some(user) => format!("bench-launch:{}", user.id),
        None => format!("bench-launch:{}", form.request().ip()),
    };
    if rate_limit::attempt(&limit_key, Limit::per_minute(8)).await?.is_err() {
        invalid!(model => "Run limit reached. Try again in a minute.");
    }

    let workspace = personal_workspace(user.as_ref(), &session);
    let run = create!(BenchmarkRun {
        workspace: workspace,
        model_key: &model.key,
        model_name: &model.name,
        model_id: &model.id,
        provider: &model.provider,
        task: &form.task,
    })
    .await?;

    if model.provider == "Built-in" {
        EvaluateBenchmark { run_id: run.id }.dispatch_sync().await?;
    } else if let Err(error) = (EvaluateBenchmark { run_id: run.id }).dispatch().await {
        tracing::error!(run_id = run.id, %error, "failed to enqueue benchmark evaluation");
        update!(BenchmarkRun::query().filter(BenchmarkRun::id.eq(run.id)) {
            status: "failed",
            error: Some("The run could not be sent to the queue."),
        })
        .await?;
    }

    Ok(Redirect::to(format!(
        "/?view=runs&workspace=personal&detail={}",
        run.id
    )))
}

#[derive(Default)]
struct DailyBucket {
    runs: usize,
    passed: i64,
    checks: i64,
    latency_sum: f64,
    latency_count: usize,
    cost: f64,
}

#[derive(Default)]
struct RankBucket {
    runs: usize,
    passed: i64,
    checks: i64,
    latency_sum: f64,
    latency_count: usize,
    cost: f64,
    priced: usize,
}

fn sort_ranking(entries: &mut [RankingEntry], sort_by: &str, sort_dir: &str) {
    let ascending = sort_dir == "asc";
    entries.sort_by(|a, b| {
        let primary = match sort_by {
            "model" => a.model_name.cmp(&b.model_name),
            "runs" => a.runs.cmp(&b.runs),
            "latency" => a.latency.total_cmp(&b.latency),
            "cost" => a.cost.total_cmp(&b.cost),
            _ => a.accuracy.total_cmp(&b.accuracy),
        };
        let ordered = if ascending { primary } else { primary.reverse() };

        ordered
            .then_with(|| b.accuracy.total_cmp(&a.accuracy))
            .then_with(|| a.latency.total_cmp(&b.latency))
            .then_with(|| a.model_name.cmp(&b.model_name))
    });
}

fn models_for_provider(models: &[crate::config::benchmarks::ModelSpec], provider: &str) -> Vec<String> {
    models
        .iter()
        .filter(|model| model.provider == provider)
        .map(|model| model.name.clone())
        .collect()
}
