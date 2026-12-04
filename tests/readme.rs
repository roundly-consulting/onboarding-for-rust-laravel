//! The README's usage example, run as written.

mod common;

use common::User;
use laravel::testing::prelude::*;
use onboarding_for_rust_laravel::{Flow, GetsOnboarded, RequireOnboarding, Step, onboarding};

async fn show() -> laravel::Result<&'static str> {
    Ok("dashboard")
}

fn create() -> Application {
    common::configure()
        .with_auth(|auth, _| {
            auth.session::<laravel::model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route
                    .get("/dashboard", show)
                    .middleware(RequireOnboarding::<User>::new());
            });
        })
        .create()
}

#[laravel::test(app = create)]
async fn the_readme_example_works(app: Application) -> laravel::Result<()> {
    onboarding().await?.register_default(
        Flow::titled("Profile Onboarding").of([
            Step::new("Upload photo")
                .cta("Upload now")
                .url("/profile/photo")
                .complete_when_filled("avatar_path"),
            Step::new("Write a bio").url("/profile/bio").complete_when_filled("bio"),
            Step::new("Take the tour")
                .optional()
                .complete_if(|user: Option<&User>| user.is_some_and(|user| user.toured)),
        ]),
    );

    let user = common::user_with_avatar("Ada").await?;

    assert!((user.onboarding_progress(None).await? - 33.33).abs() < f64::EPSILON);
    assert_eq!(
        user.next_onboarding_step(None).await?.map(|step| step.key()).as_deref(),
        Some("write-a-bio")
    );
    let data = user.onboarding(None).await?.map(|flow| flow.to_data());
    assert_eq!(data.and_then(|data| data.title).as_deref(), Some("Profile Onboarding"));

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/profile/bio");
    Ok(())
}
