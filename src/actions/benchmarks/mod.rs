mod evaluate_python;
mod evaluate_sql;
mod evaluate_swe;
mod providers;

pub use evaluate_python::evaluate_python;
pub use evaluate_sql::evaluate_sql;
pub use evaluate_swe::evaluate_swe;
pub use providers::{
    GeneratedSolution, generate_opencode_solution, generate_solution, list_mtplx_models, list_ollama_models,
    list_omlx_models,
};

#[derive(Debug, Clone, thiserror::Error)]
#[error("{0}")]
pub struct BenchmarkError(pub String);

impl BenchmarkError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

pub fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

pub fn extract_solution(content: Option<&str>, python: bool) -> Result<String, BenchmarkError> {
    let Some(raw) = content else {
        return Err(BenchmarkError::new(
            "The provider returned an empty or oversized response.",
        ));
    };
    if raw.trim().is_empty() || raw.len() > 32_768 {
        return Err(BenchmarkError::new(
            "The provider returned an empty or oversized response.",
        ));
    }

    let mut query = raw.trim();

    if let Some(after_think) = strip_thinking_prefix(query) {
        query = after_think.trim();
    }

    if let Some(unwrapped) = unwrap_code_fence(query) {
        query = unwrapped.trim();
    }

    if query.is_empty() || query.to_ascii_lowercase().starts_with("<think>") {
        return Err(BenchmarkError::new(if python {
            "The provider returned no final Python script."
        } else {
            "The provider returned no final SQL query."
        }));
    }

    Ok(query.to_owned())
}

fn strip_thinking_prefix(input: &str) -> Option<&str> {
    let lower = input.to_ascii_lowercase();

    if lower.starts_with("<think>")
        && let Some(end) = lower.find("</think>")
    {
        return Some(&input[end + "</think>".len()..]);
    }

    // Some providers omit the opening tag and put the closing tag on its own line...
    let mut offset = 0;
    for line in input.split_inclusive('\n') {
        let trimmed = line.trim_matches(|c| c == ' ' || c == '\t' || c == '\r' || c == '\n');
        offset += line.len();
        if trimmed.eq_ignore_ascii_case("</think>") {
            return Some(&input[offset..]);
        }
    }

    None
}

fn unwrap_code_fence(input: &str) -> Option<&str> {
    let rest = input.strip_prefix("```")?;
    let body = rest.strip_suffix("```")?;

    let mut lang_end = 0;
    for (idx, ch) in body.char_indices() {
        if ch.is_ascii_alphabetic() {
            lang_end = idx + ch.len_utf8();
        } else {
            break;
        }
    }

    let lang = &body[..lang_end];
    let allowed = lang.is_empty()
        || matches!(
            lang.to_ascii_lowercase().as_str(),
            "sql" | "sqlite" | "python" | "py" | "diff" | "patch"
        );
    if !allowed {
        return None;
    }

    let after_lang = &body[lang_end..];
    if !lang.is_empty() && !after_lang.is_empty() && !after_lang.starts_with(|c: char| c.is_whitespace()) {
        return None;
    }

    Some(after_lang)
}
