use laravel::auth::Auth;
use laravel::config::Section;
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::benchmarks::{list_mtplx_models, list_ollama_models, list_omlx_models};
use crate::config::benchmarks::Benchmarks;
use crate::http::handlers::benchmarks::can_use_provider;
use crate::models::User;

#[laravel::query]
pub struct RefreshQuery {
    #[default]
    pub refresh: bool,
}

#[derive(Serialize)]
pub struct ProviderModelsResponse {
    pub models: Vec<String>,
    pub error: Option<String>,
}

pub async fn index(
    Params(provider): Params<String>,
    auth: Auth<User>,
    session: Session,
    Query(query): Query<RefreshQuery>,
    config: Section<Benchmarks>,
    request: Request,
) -> laravel::Result<Json<ProviderModelsResponse>> {
    let user = auth.user().await?;

    match provider.as_str() {
        "ollama" => {
            if !can_use_provider("Ollama", user.as_ref(), &request) {
                return Err(laravel::abort(403));
            }
            match list_ollama_models(query.refresh).await {
                Ok(models) => {
                    session.put("bench_ollama_models", &models);
                    Ok(Json(ProviderModelsResponse { models, error: None }))
                }
                Err(failure) => {
                    let fallback = vec![config.ollama_model.clone()];
                    session.put("bench_ollama_models", &fallback);
                    Ok(Json(ProviderModelsResponse {
                        models: fallback,
                        error: Some(failure.0),
                    }))
                }
            }
        }
        "omlx" => {
            if !can_use_provider("oMLX", user.as_ref(), &request) {
                return Err(laravel::abort(403));
            }
            match list_omlx_models().await {
                Ok(models) => {
                    session.put("bench_omlx_models", &models);
                    Ok(Json(ProviderModelsResponse { models, error: None }))
                }
                Err(failure) => {
                    session.put("bench_omlx_models", Vec::<String>::new());
                    Ok(Json(ProviderModelsResponse {
                        models: Vec::new(),
                        error: Some(failure.0),
                    }))
                }
            }
        }
        "mtplx" => {
            if !can_use_provider("MTPLX", user.as_ref(), &request) {
                return Err(laravel::abort(403));
            }
            match list_mtplx_models().await {
                Ok(models) => {
                    session.put("bench_mtplx_models", &models);
                    Ok(Json(ProviderModelsResponse { models, error: None }))
                }
                Err(failure) => {
                    session.put("bench_mtplx_models", Vec::<String>::new());
                    Ok(Json(ProviderModelsResponse {
                        models: Vec::new(),
                        error: Some(failure.0),
                    }))
                }
            }
        }
        _ => Err(laravel::abort(404)),
    }
}
