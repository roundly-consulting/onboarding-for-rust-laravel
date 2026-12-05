//! The flow registry, the resolver and the store, through `onboarding()`.

mod common;

use std::sync::Arc;

use laravel::testing::prelude::*;
use onboarding_for_rust_laravel::{
    DEFAULT_FLOW, Flow, InMemoryOnboardingStore, ModelRef, OnboardingApi, OnboardingManager, OnboardingStore, Step,
    Subject, onboarding,
};

fn profile_flow() -> Flow {
    Flow::titled("Profile").of([Step::new("Photo").complete_when_filled("avatar_path")])
}

#[laravel::test(app = common::create)]
async fn it_works_as_a_registry(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let api = onboarding().await?;
    assert!(api.all().is_empty());
    api.register("profile", profile_flow());
    api.register("billing", Flow::titled("Billing"));
    api.register("profile", profile_flow().title("Profile v2"));

    assert!(api.has("profile"));
    assert!(!api.has("missing"));
    assert_eq!(
        api.find("profile").and_then(|flow| flow.title).as_deref(),
        Some("Profile v2")
    );
    let keys: Vec<String> = api.all().into_iter().map(|(key, _)| key).collect();
    assert_eq!(keys, ["profile", "billing"], "replacing keeps the registration order");

    api.forget("billing");
    assert!(!api.has("billing"));
    api.resolve_using(Arc::new(|_| Some("profile".to_owned())));
    assert!(api.resolver().is_some());
    api.flush();
    assert!(api.all().is_empty());
    assert!(api.resolver().is_none(), "flush clears the resolver");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_default_flow_has_a_changeable_key(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let api = onboarding().await?;
    assert_eq!(api.default_key(), DEFAULT_FLOW);
    api.register_default(profile_flow());
    assert!(api.has(DEFAULT_FLOW));

    api.set_default_key("welcome");
    api.register_default(Flow::titled("Welcome"));
    assert!(api.has("welcome"));
    let flow = api.for_subject(None, None).await?;
    assert_eq!(flow.as_ref().and_then(|flow| flow.title()), Some("Welcome"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_resolver_picks_a_flow_per_subject(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let api = onboarding().await?;
    api.register_default(Flow::titled("Default"));
    api.register("admin", Flow::titled("Admin"));
    api.register("fallback", Flow::titled("Fallback"));

    let title = async |subject: Option<&Subject>, fallback: Option<&str>| -> laravel::Result<Option<String>> {
        Ok(onboarding()
            .await?
            .resolve_for(subject, fallback)
            .await?
            .and_then(|flow| flow.title().map(str::to_owned)))
    };

    assert_eq!(
        title(None, None).await?.as_deref(),
        Some("Default"),
        "no resolver: the default flow"
    );

    api.resolve_using(Arc::new(|subject: Option<&Subject>| {
        subject.and_then(|subject| match subject.reference().kind.as_str() {
            "admin" => Some("admin".to_owned()),
            "ghost" => Some("missing".to_owned()),
            _ => None,
        })
    }));
    let admin = Subject::new(ModelRef::new("admin", 1_i64), ());
    let ghost = Subject::new(ModelRef::new("ghost", 1_i64), ());
    let user = Subject::new(ModelRef::new("user", 1_i64), ());

    assert_eq!(title(Some(&admin), None).await?.as_deref(), Some("Admin"));
    assert_eq!(
        title(Some(&ghost), None).await?.as_deref(),
        Some("Default"),
        "an unknown key falls back"
    );
    assert_eq!(title(Some(&user), Some("fallback")).await?.as_deref(), Some("Fallback"));
    assert_eq!(title(Some(&user), Some("nope")).await?, None);

    let explicit = api.for_subject(Some(&admin), Some("fallback")).await?;
    assert_eq!(
        explicit.as_ref().and_then(|flow| flow.title()),
        Some("Fallback"),
        "a key beats the resolver"
    );
    assert!(api.for_subject(None, Some("nope")).await?.is_none());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_store_hides_dismissed_optional_steps(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let api = onboarding().await?;
    assert!(!api.has_store().await?);

    let store = Arc::new(InMemoryOnboardingStore::new());
    api.use_store(Arc::clone(&store) as Arc<dyn OnboardingStore>);
    assert!(api.has_store().await?);

    let ada = Subject::new(ModelRef::new("user", 1_i64), ());
    let flow = Flow::new().of([
        Step::new("Photo").complete_if(|_: Option<&Subject>| false),
        Step::new("Bio")
            .optional()
            .dismissible()
            .complete_if(|_: Option<&Subject>| false),
        Step::new("Tour").optional().complete_if(|_: Option<&Subject>| false),
    ]);
    api.register_default(flow);

    let mut bound = api
        .for_subject(Some(&ada), None)
        .await?
        .unwrap_or_else(|| panic!("no flow"));
    bound.dismiss("bio").await?;
    bound.dismiss("tour").await?;
    bound.dismiss("photo").await?;
    bound.dismiss("missing").await?;
    assert_eq!(bound.count(), 2);
    assert!(!bound.has_step("bio"));
    assert!(
        bound
            .all()
            .iter()
            .any(|step| step.key() == "bio" && step.is_dismissed())
    );
    assert!(store.has_dismissed(Some(&ada), "bio"));
    assert!(!store.has_dismissed(Some(&ada), "tour"), "not dismissible");
    assert!(!store.has_dismissed(Some(&ada), "photo"), "required");
    assert!(bound.is_dismissed("bio").await?);

    let other = Subject::new(ModelRef::new("user", 2_i64), ());
    let theirs = api
        .for_subject(Some(&other), None)
        .await?
        .unwrap_or_else(|| panic!("no flow"));
    assert!(theirs.has_step("bio"), "dismissals are per subject");

    store.mark_completed(Some(&ada), "photo", None);
    assert!(bound.completed_at("photo").await?.is_some());
    assert_eq!(store.completion(Some(&ada), "tour"), None);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_container_store_is_used_when_none_was_given(app: Application) -> laravel::Result<()> {
    let store = Arc::new(InMemoryOnboardingStore::new());
    app.swap_as(Arc::clone(&store) as Arc<dyn OnboardingStore>);
    let api = onboarding().await?;
    assert!(api.has_store().await?);

    let flow = Flow::new().of([Step::new("Bio")
        .optional()
        .dismissible()
        .complete_if(|_: Option<&Subject>| false)]);
    store.dismiss(None, "bio");
    let bound = api.bind(&flow, None).await?;
    assert!(bound.is_empty());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_manager_adopts_another_registry(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let api = onboarding().await?;
    api.register("profile", profile_flow());
    api.set_default_key("profile");
    let copy = OnboardingManager::adopting(&*api);
    assert!(copy.has("profile"));
    assert_eq!(copy.default_key(), "profile");
    assert!(format!("{copy:?}").contains("profile"));
    assert!(copy.recorded().is_none());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn flow_bind_uses_the_registered_api(app: Application) -> laravel::Result<()> {
    let store = Arc::new(InMemoryOnboardingStore::new());
    onboarding()
        .await?
        .use_store(Arc::clone(&store) as Arc<dyn OnboardingStore>);
    let _ = &app;
    store.dismiss(None, "bio");
    let bound = Flow::new()
        .of([Step::new("Bio")
            .optional()
            .dismissible()
            .complete_if(|_: Option<&Subject>| false)])
        .bind(None)
        .await?;
    assert!(bound.store().is_some());
    assert!(bound.is_empty());
    Ok(())
}
