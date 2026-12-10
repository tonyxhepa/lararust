use std::collections::BTreeSet;
use std::path::PathBuf;

use laravel::cache;
use laravel::http::client::{self, PendingRequest, Response as ClientResponse, reqwest};
use laravel::prelude::*;
use laravel::process::{Process, ProcessTimedOut};
use laravel::str;
use serde_json::{Value, json};

use crate::actions::benchmarks::{BenchmarkError, extract_solution, truncate_chars};
use crate::config::benchmarks::{Benchmarks, TaskLanguage, find_task, schema};
use crate::models::BenchmarkRun;

const OLLAMA_MODELS_CACHE_KEY: &str = "bench.ollama.models";

#[derive(Debug, Clone)]
pub struct GeneratedSolution {
    pub solution: String,
    pub input_tokens: Option<i32>,
    pub output_tokens: Option<i32>,
    pub cost_usd: Option<f64>,
}

pub async fn list_ollama_models(force_refresh: bool) -> Result<Vec<String>, BenchmarkError> {
    if force_refresh {
        let _ = cache::forget(OLLAMA_MODELS_CACHE_KEY).await;
    } else if let Ok(Some(cached)) = cache::get::<Vec<String>>(OLLAMA_MODELS_CACHE_KEY).await {
        return Ok(cached);
    }

    let app_config = laravel::config();
    let config = app_config.section::<Benchmarks>();
    let url = format!("{}/api/tags", config.ollama_url.trim_end_matches('/'));

    let response = client::get(&url)
        .accept_json()
        .timeout(6.seconds())
        .await
        .map_err(|_| BenchmarkError::new("Ollama could not be reached. Start Ollama and refresh the model list."))?;

    if !response.successful() {
        return Err(BenchmarkError::new(format!(
            "Ollama returned HTTP {} while listing models.",
            response.status().as_u16()
        )));
    }

    let body: Value = response
        .json()
        .map_err(|_| BenchmarkError::new("Ollama returned an unexpected model list."))?;
    let Some(models) = body.get("models").and_then(Value::as_array) else {
        return Err(BenchmarkError::new("Ollama returned an unexpected model list."));
    };

    let installed: Vec<String> = models
        .iter()
        .filter_map(|item| item.get("name").and_then(Value::as_str))
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(ToOwned::to_owned)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    if installed.is_empty() {
        return Err(BenchmarkError::new("Ollama has no downloaded models."));
    }

    let _ = cache::put(OLLAMA_MODELS_CACHE_KEY, &installed, 1.minute()).await;

    Ok(installed)
}

pub async fn list_omlx_models() -> Result<Vec<String>, BenchmarkError> {
    let app_config = laravel::config();
    let config = app_config.section::<Benchmarks>();
    list_openai_compatible_models(
        "oMLX",
        "BENCH_OMLX_URL",
        "BENCH_OMLX_KEY",
        &config.omlx_url,
        config.omlx_key(),
    )
    .await
}

pub async fn list_mtplx_models() -> Result<Vec<String>, BenchmarkError> {
    let app_config = laravel::config();
    let config = app_config.section::<Benchmarks>();
    list_openai_compatible_models(
        "MTPLX",
        "BENCH_MTPLX_URL",
        "BENCH_MTPLX_KEY",
        &config.mtplx_url,
        config.mtplx_key(),
    )
    .await
}

pub async fn generate_solution(run: &BenchmarkRun) -> Result<GeneratedSolution, BenchmarkError> {
    let app_config = laravel::config();
    let config = app_config.section::<Benchmarks>();
    let task = find_task(&run.task).ok_or_else(|| BenchmarkError::new("Unknown benchmark task."))?;

    if run.provider == "Built-in" {
        return Ok(GeneratedSolution {
            solution: task.solution.to_owned(),
            input_tokens: Some(0),
            output_tokens: Some(0),
            cost_usd: Some(0.0),
        });
    }

    let is_python = task.language == TaskLanguage::Python;
    let is_swe = task.language == TaskLanguage::Swe;

    let (instruction, prompt) = if is_swe {
        let instruction = "Return only a unified diff patch that fixes the issue. Use --- a/path and +++ b/path headers followed by @@ hunks, and change only files from the repository. No Markdown, explanations, or shell commands.";
        let files: Vec<String> = task
            .repo
            .iter()
            .map(|(path, source)| format!("### {path}\n{source}"))
            .collect();
        let prompt = format!("Issue:\n{}\n\nRepository:\n{}", task.prompt, files.join("\n\n"));
        (instruction, prompt)
    } else if is_python {
        (
            "Return only a complete Python 3 script using the standard library. Read JSON from stdin and print only the requested JSON to stdout. No Markdown or explanations.",
            task.prompt.to_owned(),
        )
    } else {
        let table_schema = schema(task.table).unwrap_or_default();
        (
            "Return only one SQLite SELECT query. Do not include explanations or Markdown.",
            format!("{table_schema}\n{}", task.prompt),
        )
    };

    if run.provider == "OpenCode" {
        let mut response = generate_opencode_solution(&run.model_id, &prompt, instruction).await?;
        response.solution = extract_solution(Some(&response.solution), is_python)?;
        return Ok(response);
    }

    let messages = json!([
        { "role": "system", "content": instruction },
        { "role": "user", "content": prompt },
    ]);

    let is_ollama = run.provider == "Ollama";
    let response = match run.provider.as_str() {
        "oMLX" => {
            let base = openai_v1_base(&config.omlx_url);
            let req = local_json_request(client::post(format!("{base}/chat/completions")), config.omlx_key())
                .timeout((config.omlx_timeout as i64).seconds())
                .json(json!({
                    "model": &run.model_id,
                    "messages": messages,
                    "temperature": 0,
                    "stream": false,
                    "enable_thinking": false,
                    "max_tokens": config.omlx_max_tokens,
                }));
            req.await.map_err(|_| {
                BenchmarkError::new(
                    "Could not reach oMLX: the request timed out or the server dropped the connection. Check that oMLX is running and raise BENCH_OMLX_TIMEOUT for slow models.",
                )
            })?
        }
        "MTPLX" => {
            let base = openai_v1_base(&config.mtplx_url);
            let req = local_json_request(client::post(format!("{base}/chat/completions")), config.mtplx_key())
                .timeout((config.mtplx_timeout as i64).seconds())
                .json(json!({
                    "model": &run.model_id,
                    "messages": messages,
                    "temperature": 0,
                    "stream": false,
                    "chat_template_kwargs": { "enable_thinking": false },
                    "max_tokens": config.mtplx_max_tokens,
                }));
            req.await.map_err(|_| {
                BenchmarkError::new(
                    "Could not reach MTPLX: the request timed out or the server dropped the connection. Check that MTPLX is running and raise BENCH_MTPLX_TIMEOUT for slow models.",
                )
            })?
        }
        "Ollama" => {
            let url = format!("{}/api/chat", config.ollama_url.trim_end_matches('/'));
            no_redirect_request(client::post(&url))
                .accept_json()
                .timeout((config.ollama_timeout as i64).seconds())
                .json(json!({
                    "model": &run.model_id,
                    "messages": messages,
                    "stream": false,
                    "think": false,
                    "options": {
                        "temperature": 0,
                        "num_ctx": 4096,
                        "num_predict": config.ollama_max_tokens,
                    },
                }))
                .await
                .map_err(|_| {
                    BenchmarkError::new(format!(
                        "Could not reach {}. Check the provider connection and try again.",
                        run.provider
                    ))
                })?
        }
        _ => {
            let mut req = no_redirect_request(client::post("https://openrouter.ai/api/v1/chat/completions"))
                .accept_json()
                .timeout(55.seconds());
            if let Some(key) = config.openrouter_key() {
                req = req.token(key);
            }
            req.json(json!({
                "model": &run.model_id,
                "messages": messages,
                "temperature": 0,
                "max_tokens": if is_swe { 4096 } else { 1400 },
            }))
            .await
            .map_err(|_| {
                BenchmarkError::new(format!(
                    "Could not reach {}. Check the provider connection and try again.",
                    run.provider
                ))
            })?
        }
    };

    let body: Value = response.json().unwrap_or(Value::Null);
    let has_error = body.get("error").is_some_and(|value| !value.is_null());

    if !response.successful() || has_error {
        let detail = body
            .pointer("/error/message")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|s| truncate_chars(s, 200))
            .unwrap_or_else(|| "Check the model, credentials, and provider quota.".to_owned());

        return Err(BenchmarkError::new(format!(
            "{} declined the request (HTTP {}). {detail}",
            run.provider,
            response.status().as_u16()
        )));
    }

    let content = if is_ollama {
        body.pointer("/message/content").and_then(Value::as_str)
    } else {
        body.pointer("/choices/0/message/content").and_then(Value::as_str)
    };

    let input_tokens = if is_ollama {
        body.get("prompt_eval_count").and_then(value_as_i32)
    } else {
        body.pointer("/usage/prompt_tokens").and_then(value_as_i32)
    };
    let output_tokens = if is_ollama {
        body.get("eval_count").and_then(value_as_i32)
    } else {
        body.pointer("/usage/completion_tokens").and_then(value_as_i32)
    };

    let mut cost = body.pointer("/usage/cost").and_then(Value::as_f64);
    if cost.is_none()
        && let (Some(input), Some(output), Some(spec)) = (input_tokens, output_tokens, config.model(&run.model_key))
    {
        cost = Some((f64::from(input) * spec.input + f64::from(output) * spec.output) / 1_000_000.0);
    }

    let cost_usd = if run.provider != "OpenRouter" { Some(0.0) } else { cost };

    Ok(GeneratedSolution {
        solution: extract_solution(content, is_python)?,
        input_tokens,
        output_tokens,
        cost_usd,
    })
}

pub async fn generate_opencode_solution(
    model: &str,
    prompt: &str,
    instruction: &str,
) -> Result<GeneratedSolution, BenchmarkError> {
    if !model.starts_with("opencode/") || !model.ends_with("-free") {
        return Err(BenchmarkError::new("Select an OpenCode free-tier model."));
    }

    let app_config = laravel::config();
    let config = app_config.section::<Benchmarks>();
    let app = &app_config.app;

    let workspace = std::env::temp_dir().join(format!("benchlab-{}", str::uuid7()));
    tokio::fs::create_dir_all(&workspace)
        .await
        .map_err(|_| BenchmarkError::new("OpenCode benchmark workspace could not be created."))?;
    let _cleanup = TempDirGuard(workspace.clone());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&workspace, std::fs::Permissions::from_mode(0o700));
    }

    let settings_raw = tokio::fs::read_to_string(app.resource_path("benchmark_opencode.json"))
        .await
        .map_err(|_| BenchmarkError::new("OpenCode benchmark configuration could not be loaded."))?;
    let mut settings: Value = serde_json::from_str(&settings_raw)
        .map_err(|_| BenchmarkError::new("OpenCode benchmark configuration could not be loaded."))?;
    if let Some(system) = settings.pointer_mut("/agents/benchmark/system") {
        *system = Value::String(instruction.to_owned());
    }
    let serialized = serde_json::to_string(&settings)
        .map_err(|_| BenchmarkError::new("OpenCode benchmark configuration could not be loaded."))?;
    tokio::fs::write(workspace.join("opencode.json"), serialized)
        .await
        .map_err(|_| BenchmarkError::new("OpenCode benchmark configuration could not be loaded."))?;

    let state = app.storage_path("app/private/opencode");
    let mut process = Process::new([
        config.opencode_binary.as_str(),
        "run",
        "--standalone",
        "--archived",
        "--title",
        "BenchLab evaluation",
        "--agent",
        "benchmark",
        "--format",
        "json",
        "--model",
        model,
        prompt,
    ])
    .path(&workspace)
    .timeout(55.seconds())
    .without_inheriting_env();

    for key in ["PATH", "HOME", "USER", "LANG", "TMPDIR", "SystemRoot", "TEMP", "TMP"] {
        if let Ok(value) = std::env::var(key) {
            process = process.env(key, value);
        }
    }

    process = process
        .env("OPENCODE_DISABLE_CLAUDE_CODE", "1")
        .env("XDG_CONFIG_HOME", state.join("config").to_string_lossy().as_ref())
        .env("XDG_DATA_HOME", state.join("data").to_string_lossy().as_ref())
        .env("XDG_STATE_HOME", state.join("state").to_string_lossy().as_ref())
        .env("XDG_CACHE_HOME", state.join("cache").to_string_lossy().as_ref());

    let result = match process.run().await {
        Ok(result) => result,
        Err(error) if error.downcast_ref::<ProcessTimedOut>().is_some() => {
            return Err(BenchmarkError::new(
                "OpenCode did not finish within the benchmark time limit.",
            ));
        }
        Err(_) => {
            return Err(BenchmarkError::new(
                "OpenCode could not run the selected model. Check BENCH_OPENCODE_BINARY and the installed CLI version.",
            ));
        }
    };

    let mut text = Vec::new();
    let mut input_tokens: Option<i32> = None;
    let mut output_tokens: Option<i32> = None;

    for line in result.output().lines() {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match event.get("type").and_then(Value::as_str) {
            Some("error") => {
                let status = event.pointer("/error/status").and_then(Value::as_u64);
                let message = match status {
                    Some(429) => {
                        "OpenCode free quota is exhausted or rate-limited. Try again after the provider resets the limit."
                    }
                    Some(401 | 403) => "OpenCode denied access to this free model.",
                    _ => "OpenCode could not generate a response. Check free model availability.",
                };
                return Err(BenchmarkError::new(message));
            }
            Some("text") => {
                let chunk = event.pointer("/part/text").and_then(Value::as_str).unwrap_or_default();
                text.push(chunk.to_owned());
            }
            Some("step_finish") => {
                if let Some(tokens) = event.pointer("/part/tokens") {
                    if let Some(input) = tokens.get("input").and_then(value_as_i32) {
                        let read = tokens.pointer("/cache/read").and_then(value_as_i32).unwrap_or(0);
                        let write = tokens.pointer("/cache/write").and_then(value_as_i32).unwrap_or(0);
                        input_tokens = Some(input_tokens.unwrap_or(0) + input + read + write);
                    }
                    if let Some(output) = tokens.get("output").and_then(value_as_i32) {
                        let reasoning = tokens.get("reasoning").and_then(value_as_i32).unwrap_or(0);
                        output_tokens = Some(output_tokens.unwrap_or(0) + output + reasoning);
                    }
                }
            }
            _ => {}
        }
    }

    if !result.successful() {
        return Err(BenchmarkError::new(
            "OpenCode could not run the selected model. Check BENCH_OPENCODE_BINARY and the installed CLI version.",
        ));
    }

    Ok(GeneratedSolution {
        solution: text.join("\n"),
        input_tokens,
        output_tokens,
        cost_usd: Some(0.0),
    })
}

async fn list_openai_compatible_models(
    provider: &str,
    url_env: &str,
    key_env: &str,
    raw_url: &str,
    api_key: Option<&str>,
) -> Result<Vec<String>, BenchmarkError> {
    let base = openai_v1_base(raw_url);
    let response = local_json_request(client::get(format!("{base}/models")), api_key)
        .timeout(6.seconds())
        .await
        .map_err(|_| {
            BenchmarkError::new(format!(
                "Could not reach {provider}. Start its server, check {url_env}, and refresh."
            ))
        })?;

    if response.status() == 401 || response.status() == 403 {
        return Err(BenchmarkError::new(format!(
            "{provider} denied access. Check {key_env} and refresh."
        )));
    }

    let body: Result<Value, _> = response.json();
    let models = body
        .ok()
        .and_then(|value| value.get("data").and_then(Value::as_array).cloned());

    let Some(models) = models else {
        return Err(BenchmarkError::new(openai_list_failure(provider, url_env, &response)));
    };
    if !response.successful() {
        return Err(BenchmarkError::new(openai_list_failure(provider, url_env, &response)));
    }

    let ids: Vec<String> = models
        .iter()
        .filter(|entry| {
            entry.is_object()
                && match entry.get("model_type") {
                    None | Some(Value::Null) => true,
                    Some(Value::String(kind)) => kind == "llm" || kind == "vlm",
                    _ => false,
                }
        })
        .filter_map(|entry| entry.get("id").and_then(Value::as_str))
        .filter(|id| !id.trim().is_empty() && id.chars().count() <= 255)
        .map(ToOwned::to_owned)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    if ids.is_empty() {
        return Err(BenchmarkError::new(format!(
            "No chat models found. Add a chat model in {provider} and refresh."
        )));
    }

    Ok(ids)
}

fn openai_list_failure(provider: &str, url_env: &str, response: &ClientResponse) -> String {
    let content_type = response.header("content-type").unwrap_or_default().to_ascii_lowercase();
    let status = response.status().as_u16();
    if !content_type.contains("json") {
        return format!(
            "{provider} returned a non-JSON response (HTTP {status}). Check {url_env}: the BenchLab web server also uses port 8000."
        );
    }

    format!("Could not list {provider} models (HTTP {status}). Check {url_env} and refresh.")
}

fn openai_v1_base(url: &str) -> String {
    let trimmed = url.trim_end_matches('/');
    if trimmed.ends_with("/v1") {
        trimmed.to_owned()
    } else {
        format!("{trimmed}/v1")
    }
}

fn no_redirect_request(request: PendingRequest) -> PendingRequest {
    request.configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()))
}

fn local_json_request(request: PendingRequest, api_key: Option<&str>) -> PendingRequest {
    let req = no_redirect_request(request).accept_json();
    match api_key {
        Some(key) => req.token(key),
        None => req,
    }
}

fn value_as_i32(value: &Value) -> Option<i32> {
    value.as_i64().and_then(|v| i32::try_from(v).ok())
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
