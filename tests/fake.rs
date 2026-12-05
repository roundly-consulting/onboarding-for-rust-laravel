//! `OnboardingFake`: recorded announcements and dismissals, and a seedable store.

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use laravel::event;
use laravel::testing::prelude::*;
use onboarding_for_rust_laravel::{
    Flow, FlowCompleted, GetsOnboarded, InMemoryOnboardingStore, OnboardingApi, OnboardingFake, OnboardingStore, Step,
    StepCompleted, Subject, onboarding,
};

fn flow() -> Flow {
    Flow::titled("Profile").of([
        Step::new("Photo").complete_if(|_: Option<&Subject>| true),
        Step::new("Bio")
            .optional()
            .dismissible()
            .complete_if(|_: Option<&Subject>| false),
        Step::new("Name").dismissible().complete_if(|_: Option<&Subject>| true),
    ])
}

/// The panic message of `check`.
fn failure(check: impl FnOnce()) -> String {
    match catch_unwind(AssertUnwindSafe(check)) {
        Ok(()) => panic!("the assertion passed"),
        Err(payload) => payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|message| (*message).to_owned()))
            .unwrap_or_default(),
    }
}

#[laravel::test(app = common::create)]
async fn it_records_announcements_instead_of_dispatching(app: Application) -> laravel::Result<()> {
    onboarding().await?.register_default(flow());
    let fake = OnboardingFake::install(&app).await?;
    let events = event::fake();
    let user = common::user("Ada").await?;

    fake.assert_nothing_recorded();
    user.onboarding(None)
        .await?
        .unwrap_or_else(|| panic!("no flow"))
        .record(None)
        .await?;

    events.assert_not_dispatched::<StepCompleted>();
    events.assert_not_dispatched::<FlowCompleted>();
    fake.assert_step_completed("photo")
        .assert_step_completed_where("name", |event| {
            event.subject.as_ref().is_some_and(|subject| subject.kind == "user")
        })
        .assert_step_not_completed("bio")
        .assert_flow_completed(None)
        .assert_flow_completed(Some("Profile"));
    assert_eq!(fake.recorded_so_far().steps.len(), 2);

    assert_eq!(
        failure(|| {
            fake.assert_step_completed("bio");
        }),
        "The expected [StepCompleted] event for onboarding step [bio] was not dispatched."
    );
    assert_eq!(
        failure(|| {
            fake.assert_step_not_completed("photo");
        }),
        "The unexpected [StepCompleted] event for onboarding step [photo] was dispatched."
    );
    assert_eq!(
        failure(|| {
            fake.assert_flow_completed(Some("Other"));
        }),
        "The expected [FlowCompleted] event was not dispatched."
    );
    assert_eq!(
        failure(|| {
            fake.assert_nothing_recorded();
        }),
        "The unexpected [StepCompleted] event was dispatched."
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_keeps_the_flows_and_resolver_registered_before(app: Application) -> laravel::Result<()> {
    let api = onboarding().await?;
    api.register("profile", flow());
    api.set_default_key("profile");
    api.resolve_using(Arc::new(|_| None));
    let fake = OnboardingFake::install(&app).await?;
    assert!(fake.has("profile"));
    assert_eq!(fake.default_key(), "profile");
    assert!(fake.resolver().is_some());
    assert!(fake.has_store().await?);

    let again = OnboardingFake::install(&app).await?;
    assert!(again.find("profile").is_some(), "faking again keeps the flows");
    assert!(format!("{again:?}").contains("OnboardingFake"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn faking_again_keeps_what_was_recorded(app: Application) -> laravel::Result<()> {
    onboarding().await?.register_default(flow());
    let first = OnboardingFake::install(&app).await?;
    let user = common::user("Ada").await?;
    user.onboarding(None)
        .await?
        .unwrap_or_else(|| panic!("no flow"))
        .record(None)
        .await?;
    first.assert_step_completed("photo");

    let second = OnboardingFake::install(&app).await?;
    second.assert_step_completed("photo");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn seeded_completions_are_reported_and_not_announced(app: Application) -> laravel::Result<()> {
    onboarding().await?.register_default(flow());
    let fake = OnboardingFake::install(&app).await?;
    let user = common::user("Ada").await?;
    let subject = user.onboarding_subject();
    fake.seed_completed(Some(&subject), &["photo", "name"]);

    let flow = user.onboarding(None).await?.unwrap_or_else(|| panic!("no flow"));
    assert!(flow.completed_at("photo").await?.is_some());
    flow.record(None).await?;
    fake.assert_step_not_completed("photo")
        .assert_step_not_completed("name");
    fake.assert_flow_completed(None);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn seeded_dismissals_drop_steps_out(app: Application) -> laravel::Result<()> {
    onboarding().await?.register_default(flow());
    let fake = OnboardingFake::install(&app).await?;
    let user = common::user("Ada").await?;
    fake.seed_dismissed(Some(&user.onboarding_subject()), &["bio"]);
    let flow = user.onboarding(None).await?.unwrap_or_else(|| panic!("no flow"));
    assert!(!flow.has_step("bio"));
    assert!(fake.memory().has_dismissed(Some(&user.onboarding_subject()), "bio"));
    fake.assert_nothing_dismissed();
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_records_dismissals_from_every_path(app: Application) -> laravel::Result<()> {
    onboarding().await?.register_default(flow());
    let fake = OnboardingFake::install(&app).await?;
    let ada = common::user("Ada").await?;
    let bob = common::user("Bob").await?;
    let ada_subject = ada.onboarding_subject();
    let bob_subject = bob.onboarding_subject();

    ada.dismiss_onboarding_step("bio", None).await?;
    fake.assert_dismissed("bio", None)
        .assert_dismissed("bio", Some(&ada_subject))
        .assert_not_dismissed("bio", Some(&bob_subject));
    assert!(!ada.onboarding(None).await?.is_some_and(|flow| flow.has_step("bio")));

    let flow = bob.onboarding(None).await?.unwrap_or_else(|| panic!("no flow"));
    onboarding().await?.dismiss_step(&flow, "bio").await?;
    fake.assert_dismissed("bio", Some(&bob_subject));

    // A required step flagged dismissible is never dismissed.
    ada.dismiss_onboarding_step("name", None).await?;
    fake.assert_not_dismissed("name", None);
    assert_eq!(fake.recorded_so_far().dismissals.len(), 2);

    assert_eq!(
        failure(|| {
            fake.assert_nothing_dismissed();
        }),
        "Expected no onboarding step to be dismissed, but some were."
    );
    assert_eq!(
        failure(|| {
            fake.assert_dismissed("name", None);
        }),
        "Expected onboarding step [name] to be dismissed, but it was not."
    );
    assert_eq!(
        failure(|| {
            fake.assert_not_dismissed("bio", Some(&ada_subject));
        }),
        "Expected onboarding step [bio] not to be dismissed for the given subject, but it was."
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn use_store_is_ignored_under_the_fake(app: Application) -> laravel::Result<()> {
    let fake = OnboardingFake::install(&app).await?;
    let real = Arc::new(InMemoryOnboardingStore::new());
    onboarding()
        .await?
        .use_store(Arc::clone(&real) as Arc<dyn OnboardingStore>);
    let store = fake.store().await?.unwrap_or_else(|| panic!("no store"));
    store.mark_dismissed(None, "bio").await?;
    assert!(fake.memory().has_dismissed(None, "bio"));
    assert!(!real.has_dismissed(None, "bio"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_fake_forwards_the_registry(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let fake = OnboardingFake::default();
    fake.register("a", Flow::titled("A"));
    fake.register_default(Flow::titled("Default"));
    assert_eq!(fake.all().len(), 2);
    assert!(fake.for_subject(None, Some("a")).await?.is_some());
    assert!(fake.resolve_for(None, None).await?.is_some());
    assert!(fake.bind(&Flow::new(), None).await?.is_empty());
    fake.forget("a");
    assert!(!fake.has("a"));
    fake.flush();
    assert!(fake.all().is_empty());
    let fresh = OnboardingFake::adopting(&*Arc::new(OnboardingFake::new()));
    assert!(
        fresh
            .recorded()
            .is_some_and(|recorded| recorded == onboarding_for_rust_laravel::Recorded::default())
    );
    Ok(())
}
