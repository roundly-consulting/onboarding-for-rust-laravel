//! `record` announces completions; reads never do.

mod common;

use std::sync::Arc;

use laravel::event;
use laravel::testing::prelude::*;
use onboarding_for_rust_laravel::{
    BoundFlow, Flow, FlowCompleted, GetsOnboarded, InMemoryOnboardingStore, OnboardingStore, Step, StepCompleted,
    Subject, onboarding,
};

fn flow(required_done: bool) -> Flow {
    Flow::titled("Profile").of([
        Step::new("Photo").complete_if(|_: Option<&Subject>| true),
        Step::new("Bio").complete_if(move |_: Option<&Subject>| required_done),
        Step::new("Tour").optional().complete_if(|_: Option<&Subject>| true),
        Step::new("Later").optional().complete_if(|_: Option<&Subject>| false),
    ])
}

async fn bound(flow: Flow) -> laravel::Result<BoundFlow> {
    let user = common::user("Ada").await?;
    onboarding().await?.register_default(flow);
    Ok(user.onboarding(None).await?.unwrap_or_else(|| panic!("no flow")))
}

#[laravel::test(app = common::create)]
async fn every_complete_step_is_announced_then_the_flow(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let events = event::fake();
    let flow = bound(flow(true)).await?;
    events.assert_not_dispatched::<StepCompleted>();
    events.assert_not_dispatched::<FlowCompleted>();
    flow.record(None).await?;
    events.assert_dispatched_times::<StepCompleted>(3);
    events.assert_dispatched_where::<StepCompleted>(|event| {
        event.step.key == "photo" && event.subject.as_ref().is_some_and(|subject| subject.kind == "user")
    });
    events.assert_not_dispatched_where::<StepCompleted>(|event| event.step.key == "later");
    events.assert_dispatched_where::<FlowCompleted>(|event| {
        event.flow.title.as_deref() == Some("Profile") && event.subject.is_some()
    });
    Ok(())
}

#[laravel::test(app = common::create)]
async fn an_incomplete_flow_announces_only_its_steps(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let events = event::fake();
    bound(flow(false)).await?.record(None).await?;
    events.assert_dispatched_times::<StepCompleted>(2);
    events.assert_not_dispatched::<FlowCompleted>();
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_targeted_record_announces_only_that_step(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let events = event::fake();
    let flow = bound(flow(true)).await?;

    flow.record(Some("photo")).await?;
    events.assert_dispatched_times::<StepCompleted>(1);
    events.assert_dispatched_times::<FlowCompleted>(1);

    flow.record(Some("tour")).await?;
    events.assert_dispatched_times::<StepCompleted>(2);
    events.assert_dispatched_times::<FlowCompleted>(1);

    flow.record(Some("later")).await?;
    flow.record(Some("missing")).await?;
    events.assert_dispatched_times::<StepCompleted>(2);
    events.assert_dispatched_times::<FlowCompleted>(1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_targeted_record_of_an_incomplete_flow_never_finishes_it(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let events = event::fake();
    bound(flow(false)).await?.record(Some("photo")).await?;
    events.assert_dispatched_times::<StepCompleted>(1);
    events.assert_not_dispatched::<FlowCompleted>();
    Ok(())
}

#[laravel::test(app = common::create)]
async fn steps_the_store_completed_are_not_announced_again(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let store = Arc::new(InMemoryOnboardingStore::new());
    onboarding()
        .await?
        .use_store(Arc::clone(&store) as Arc<dyn OnboardingStore>);
    let events = event::fake();
    let flow = bound(flow(true)).await?;
    store.mark_completed(flow.subject(), "photo", None);

    flow.record(Some("photo")).await?;
    events.assert_not_dispatched::<StepCompleted>();
    events.assert_not_dispatched::<FlowCompleted>();

    flow.record(None).await?;
    events.assert_dispatched_times::<StepCompleted>(2);
    events.assert_not_dispatched_where::<StepCompleted>(|event| event.step.key == "photo");
    events.assert_dispatched_times::<FlowCompleted>(1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn events_serialize_without_class_names(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let events = event::fake();
    bound(flow(true)).await?.record(None).await?;
    for event in events.dispatched::<FlowCompleted>() {
        let json = serde_json::to_value(&*event).map_err(laravel::Error::from)?;
        testing_for_rust_laravel::json::assert_no_class_names(&json);
        assert_eq!(json["subject"]["type"], "user");
    }
    Ok(())
}
