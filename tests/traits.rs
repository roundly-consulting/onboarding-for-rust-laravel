//! `GetsOnboarded` on a host model.

mod common;

use std::sync::Arc;

use common::{Admin, User};
use laravel::testing::prelude::*;
use onboarding_for_rust_laravel::{Flow, GetsOnboarded, Step, Subject, onboarding};

fn profile_flow() -> Flow {
    Flow::titled("Profile").of([
        Step::new("Photo").complete_when_filled("avatar_path"),
        Step::new("Bio").complete_when_filled("bio"),
        Step::new("Tour").optional().complete_if(|_: Option<&User>| false),
    ])
}

#[laravel::test(app = common::create)]
async fn without_a_flow_the_readers_report_safe_defaults(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let user = common::user("Ada").await?;
    assert!(user.onboarding(None).await?.is_none());
    assert!(user.resolved_onboarding().await?.is_none());
    assert!(!user.has_completed_onboarding(None).await?);
    assert!(!user.is_onboarding(None).await?);
    assert!(user.onboarding_progress(None).await?.abs() < f64::EPSILON);
    assert!(user.next_onboarding_step(None).await?.is_none());
    user.dismiss_onboarding_step("bio", None).await?;
    assert_eq!(user.default_onboarding_key(), None);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_readers_bind_the_model(app: Application) -> laravel::Result<()> {
    let _ = &app;
    onboarding().await?.register_default(profile_flow());
    let user = common::user_with_avatar("Ada").await?;

    let flow = user.onboarding(None).await?.unwrap_or_else(|| panic!("no flow"));
    assert!(
        flow.subject()
            .is_some_and(onboarding_for_rust_laravel::Subject::is::<User>)
    );
    assert!(user.is_onboarding(None).await?);
    assert!(!user.has_completed_onboarding(None).await?);
    assert!((user.onboarding_progress(None).await? - 33.33).abs() < f64::EPSILON);
    assert_eq!(
        user.next_onboarding_step(None).await?.map(|step| step.key()).as_deref(),
        Some("bio")
    );

    let mut done = user.clone();
    laravel::model::update!(done { bio: "Hi" }).await?;
    assert!(done.has_completed_onboarding(None).await?);
    assert!(!done.is_onboarding(None).await?);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_default_flow_is_used_when_nothing_is_registered(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let user = common::user("Ada").await?;
    let flow = user.onboarding_or(None, &profile_flow()).await?;
    assert_eq!(flow.title(), Some("Profile"));
    assert!(flow.subject().is_some());

    onboarding().await?.register("other", Flow::titled("Other"));
    let flow = user.onboarding_or(Some("other"), &profile_flow()).await?;
    assert_eq!(flow.title(), Some("Other"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_resolver_then_the_models_default_key_choose_the_flow(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let api = onboarding().await?;
    api.register_default(Flow::titled("Default"));
    api.register("admin", Flow::titled("Admin"));
    api.register("vip", Flow::titled("Vip"));

    let user = common::user("Ada").await?;
    let admin = common::admin("Root").await?;
    assert_eq!(title(user.onboarding(None).await?), Some("Default".into()));
    assert_eq!(
        title(admin.onboarding(None).await?),
        Some("Admin".into()),
        "the model's default key"
    );
    assert_eq!(title(admin.resolved_onboarding().await?), Some("Default".into()));
    assert_eq!(title(admin.onboarding(Some("vip")).await?), Some("Vip".into()));

    api.resolve_using(Arc::new(|subject: Option<&Subject>| {
        subject
            .and_then(|subject| subject.downcast::<Admin>())
            .filter(|admin| admin.name == "Root")
            .map(|_| "vip".to_owned())
    }));
    assert_eq!(
        title(admin.onboarding(None).await?),
        Some("Vip".into()),
        "the resolver wins"
    );
    assert_eq!(
        title(admin.onboarding(Some("admin")).await?),
        Some("Admin".into()),
        "an explicit key wins"
    );
    assert_eq!(title(user.onboarding(None).await?), Some("Default".into()));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_shared_flow_is_read_per_subject(app: Application) -> laravel::Result<()> {
    let _ = &app;
    onboarding().await?.register_default(profile_flow());
    let with = common::user_with_avatar("Ada").await?;
    let without = common::user("Bob").await?;
    let first = with.onboarding(None).await?.unwrap_or_else(|| panic!("no flow"));
    let second = without.onboarding(None).await?.unwrap_or_else(|| panic!("no flow"));
    assert!(
        first
            .step("photo")
            .is_some_and(onboarding_for_rust_laravel::BoundStep::is_completed)
    );
    assert!(
        second
            .step("photo")
            .is_some_and(onboarding_for_rust_laravel::BoundStep::is_not_completed)
    );
    assert!(
        first
            .step("photo")
            .is_some_and(onboarding_for_rust_laravel::BoundStep::is_completed),
        "unchanged by the second read"
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_subject_carries_the_models_reference(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let user = common::user("Ada").await?;
    let subject = user.onboarding_subject();
    assert_eq!(subject.reference().kind, "user");
    assert_eq!(subject.get("name").and_then(|name| name.as_str()), Some("Ada"));
    assert!(
        subject.get("password").is_none(),
        "skipped fields never reach the attributes"
    );
    assert!(subject.downcast::<User>().is_some_and(|model| model.id == user.id));
    Ok(())
}

fn title(flow: Option<onboarding_for_rust_laravel::BoundFlow>) -> Option<String> {
    flow.and_then(|flow| flow.title().map(str::to_owned))
}
