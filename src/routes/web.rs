use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{auth, benchmarks, profile, provider_models};

pub fn routes(route: &mut Router) {
    route.get("/", benchmarks::index);
    route.post("/benchmarks", benchmarks::store);
    route.get("/benchmarks/{id}", benchmarks::show);
    route.get("/providers/{provider}/models", provider_models::index);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
        route.get("/register", auth::show_register);
        route.post("/register", auth::register);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard", benchmarks::dashboard);
        route.post("/logout", auth::logout);
        route.get("/settings/profile", profile::edit);
        route.patch("/settings/profile", profile::update);
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
