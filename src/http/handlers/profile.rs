use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProfile {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> Page {
    inertia::render(
        "Settings/Profile",
        props! {
            profile => serde_json::json!({
                "name": user.name,
                "email": user.email,
            }),
        },
    )
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateProfile>,
) -> laravel::Result<Redirect> {
    let email_taken = User::query()
        .filter(User::email.eq(&form.email) & User::id.ne(user.id))
        .exists()
        .await?;
    if email_taken {
        invalid!(email => "The email has already been taken.");
    }

    update!(user {
        name: &form.name,
        email: &form.email,
    })
    .await?;

    inertia::flash("status", "Profile updated.")?;

    Ok(redirect!(edit))
}
