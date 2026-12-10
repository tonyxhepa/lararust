mod benchmark_runs;

use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

pub use benchmark_runs::benchmark_runs;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    benchmark_runs().await?;

    User::first_or_create(
        User::email.eq("test@example.com"),
        create!(User::factory() {
            name: "Test User",
            email: "test@example.com",
        }),
    )
    .await?;

    Ok(())
}
