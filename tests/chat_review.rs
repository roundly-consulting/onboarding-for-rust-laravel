//! The claude.ai chat review findings (2026-12-15), pinned.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::User;
use laravel::testing::prelude::*;
use onboarding_for_rust_laravel::{
    Flow, ModelRef, OnboardingApi, OnboardingFake, OnboardingManager, RequireOnboarding, Step, Subject, onboarding,
};
use serde_json::json;

#[test]
fn f1_a_resolver_that_writes_the_registry_does_not_deadlock() {
    let manager = Arc::new(OnboardingManager::new());
    manager.register_default(Flow::new().of([Step::new("Card").url("/billing")]));
    let inner = Arc::downgrade(&manager);
    manager.resolve_using(Arc::new(move |_| {
        if let Some(manager) = inner.upgrade() {
            manager.register("extra", Flow::new().of([Step::new("Extra").url("/extra")]));
            let _ = manager.has("extra");
        }
        Some("extra".to_owned())
    }));

    let (done, finished) = std::sync::mpsc::channel();
    let worker = Arc::clone(&manager);
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let chosen = runtime.block_on(async {
            let flow = worker.for_subject(None, None).await;
            let resolved = worker.resolve_for(None, None).await;
            (flow.map(|flow| flow.is_some()), resolved.map(|flow| flow.is_some()))
        });
        let _ = done.send(chosen);
    });
    let chosen = finished
        .recv_timeout(Duration::from_secs(10))
        .expect("for_subject deadlocked on a resolver that writes the registry");
    assert!(matches!(chosen, (Ok(true), Ok(true))));
}

async fn dashboard() -> laravel::Result<&'static str> {
    Ok("dashboard")
}

async fn billing() -> laravel::Result<&'static str> {
    Ok("billing")
}

async fn unmounted() -> laravel::Result<&'static str> {
    Ok("unmounted")
}

fn create() -> Application {
    common::configure()
        .with_auth(|auth, _| {
            auth.session::<laravel::model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route
                    .get("/dashboard", dashboard)
                    .middleware(RequireOnboarding::<User>::new());
                route
                    .get("/billing/setup", billing)
                    .middleware(RequireOnboarding::<User>::new());
            });
        })
        .create()
}

#[laravel::test(app = create)]
async fn f2_an_unmounted_route_falls_back_to_the_url(app: Application) -> laravel::Result<()> {
    onboarding().await?.register_default(
        Flow::new().of([Step::new("Card")
            .route(unmounted, Vec::<(String, String)>::new())
            .url("/billing/setup")
            .complete_if(|_: Option<&User>| false)]),
    );
    let user = common::user("Ada").await?;
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/billing/setup");
    app.get("/billing/setup").acting_as(&user).await.assert_ok();
    Ok(())
}

#[test]
fn f3_the_fake_seeds_completions_outside_an_application() {
    let subject = Subject::new(ModelRef::new("user", 1), json!({}));
    let fake = OnboardingFake::new();
    fake.seed_completed(Some(&subject), &["photo"]);
}

#[test]
fn f4_with_attribute_walks_lists_by_index() {
    let subject = Subject::new(ModelRef::new("user", 1), json!({"teams": [{"id": 4}, {"id": 5}]}))
        .with_attribute("teams.1.secret", json!("x"))
        .with_attribute("teams.2.id", json!(6));
    assert_eq!(subject.get("teams.0.id"), Some(&json!(4)));
    assert_eq!(subject.get("teams.1.id"), Some(&json!(5)));
    assert_eq!(subject.get("teams.1.secret"), Some(&json!("x")));
    assert_eq!(subject.get("teams.2.id"), Some(&json!(6)));

    let gapped = Subject::new(ModelRef::new("user", 1), json!({"tags": ["a"]})).with_attribute("tags.5", json!("z"));
    assert_eq!(gapped.get("tags.0"), Some(&json!("a")));
    assert_eq!(gapped.get("tags.5"), Some(&json!("z")));
}
