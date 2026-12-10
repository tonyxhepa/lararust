use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_can_register_login_update_profile_and_logout(app: Application) -> laravel::Result<()> {
    app.get("/register")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Register");

    app.post("/register")
        .form([
            ("name", "Ada Lovelace"),
            ("email", "ada@example.com"),
            ("password", "secret-password-123"),
            ("password_confirmation", "secret-password-123"),
        ])
        .await
        .assert_redirect_to("/");

    app.assert_database_has("users", json!({ "email": "ada@example.com" }))
        .await;

    let user = User::first_where(User::email.eq("ada@example.com"))
        .await?
        .expect("registered user should exist");
    assert_eq!(user.initials(), "AL");
    assert!(user.is_verified());

    app.get("/settings/profile")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Profile")
        .equals("profile.email", "ada@example.com");

    app.patch("/settings/profile")
        .acting_as(&user)
        .form([("name", "Ada King"), ("email", "ada.king@example.com")])
        .await
        .assert_redirect();

    app.assert_database_has(
        "users",
        json!({ "id": user.id, "name": "Ada King", "email": "ada.king@example.com" }),
    )
    .await;

    app.post("/logout").acting_as(&user).await.assert_redirect_to("/");

    app.get("/settings/profile").await.assert_redirect_to("/login");

    app.post("/login")
        .form([("email", "ada.king@example.com"), ("password", "secret-password-123")])
        .await
        .assert_redirect_to("/");

    Ok(())
}
