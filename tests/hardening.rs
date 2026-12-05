//! Fixes from the wave 2b dual review: fields the subject never serializes, a store that fails
//! to resolve, and a dismissal without a store.

mod common;

use std::sync::Arc;

use common::User;
use laravel::event;
use laravel::testing::prelude::*;
use onboarding_for_rust_laravel::actions::DismissStep;
use onboarding_for_rust_laravel::{Flow, GetsOnboarded, OnboardingStore, Step, StepCompleted, Subject, onboarding};
use serde_json::json;

#[laravel::test(app = common::create)]
async fn a_hidden_field_can_be_exposed_to_the_attribute_helpers(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let user = common::user("Ada").await?;
    let flow = Flow::new()
        .step(Step::new("Set a password").complete_when_filled("password"))
        .step(
            Step::new("Enable 2FA")
                .optional()
                .exclude_when_filled("two_factor_secret"),
        );

    let plain = onboarding()
        .await?
        .bind(&flow, Some(&user.onboarding_subject()))
        .await?;
    assert!(!plain.is_completed(), "a skipped field is never in the serialized form");

    let subject = Subject::of(&user)
        .with_attribute("password", json!(true))
        .with_attribute("two_factor_secret", json!("set"));
    assert_eq!(subject.get("name").and_then(|name| name.as_str()), Some("Ada"));
    let exposed = onboarding().await?.bind(&flow, Some(&subject)).await?;
    assert!(exposed.is_completed());
    assert_eq!(exposed.count(), 1, "the 2FA step is excluded");
    Ok(())
}

fn create_with_failing_store() -> Application {
    common::configure()
        .with_services(|app| {
            app.singleton_as::<dyn OnboardingStore, _, _>(|_| async {
                Err(laravel::Error::msg("the store's database is down"))
            });
        })
        .create()
}

#[laravel::test(app = create_with_failing_store)]
async fn a_store_that_fails_to_resolve_fails_the_read_and_the_record(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let events = event::fake();
    let user = common::user("Ada").await?;
    let flow = Flow::new().step(Step::new("Say hi").complete_if(|_: Option<&User>| true));
    let bound = onboarding().await?.bind(&flow, Some(&user.onboarding_subject())).await;
    let Err(error) = bound else {
        panic!("a failing store must not read as no store");
    };
    assert!(error.to_string().contains("database is down"), "{error}");
    events.assert_not_dispatched::<StepCompleted>();
    Ok(())
}

#[laravel::test(app = common::create)]
async fn without_a_store_nothing_counts_as_dismissed(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let flow = Flow::new()
        .step(Step::new("Tour").optional().dismissible())
        .step(Step::new("Profile"));
    let bound = onboarding().await?.bind(&flow, None).await?;
    assert_eq!(DismissStep::new().execute(&bound, "tour", None).await?, None);
    let store: Arc<dyn OnboardingStore> = Arc::new(onboarding_for_rust_laravel::InMemoryOnboardingStore::new());
    assert_eq!(
        DismissStep::new().execute(&bound, "tour", Some(&store)).await?,
        Some("tour".to_owned())
    );
    Ok(())
}
