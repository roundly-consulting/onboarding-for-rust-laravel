//! `RequireOnboarding` sends unfinished users to their next required step.

mod common;

use std::sync::Arc;

use common::User;
use laravel::testing::prelude::*;
use onboarding_for_rust_laravel::{Flow, RequireOnboarding, Step, Subject, onboarding};

async fn dashboard() -> laravel::Result<&'static str> {
    Ok("dashboard")
}

async fn setup() -> laravel::Result<&'static str> {
    Ok("setup")
}

async fn team() -> laravel::Result<&'static str> {
    Ok("team")
}

async fn billing() -> laravel::Result<&'static str> {
    Ok("billing")
}

async fn admin() -> laravel::Result<&'static str> {
    Ok("admin")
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
                route.get("/setup", setup).middleware(RequireOnboarding::<User>::new());
                route
                    .get("/teams/{team}", team)
                    .middleware(RequireOnboarding::<User>::new());
                route
                    .get("/billing/setup", billing)
                    .middleware(RequireOnboarding::<User>::default());
                route
                    .get("/admin", admin)
                    .middleware(RequireOnboarding::<User>::flow("admin"));
            });
        })
        .create()
}

fn pending() -> impl Fn(Option<&Subject>) -> bool + Send + Sync + 'static {
    |_| false
}

async fn register(flow: Flow) -> laravel::Result<()> {
    onboarding().await?.register_default(flow);
    Ok(())
}

#[laravel::test(app = create)]
async fn a_guest_passes_untouched(app: Application) -> laravel::Result<()> {
    register(Flow::new().of([Step::new("Card").url("/billing/setup").complete_if(pending())])).await?;
    app.get("/dashboard").await.assert_ok().assert_see("dashboard");
    Ok(())
}

#[laravel::test(app = create)]
async fn an_unfinished_user_is_sent_to_the_url_target(app: Application) -> laravel::Result<()> {
    register(Flow::new().of([Step::new("Card").url("/billing/setup").complete_if(pending())])).await?;
    let user = common::user("Ada").await?;
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/billing/setup");
    app.get("/billing/setup").acting_as(&user).await.assert_ok();
    app.get("/billing/setup?step=1#top").acting_as(&user).await.assert_ok();
    Ok(())
}

#[laravel::test(app = create)]
async fn an_unfinished_user_is_sent_to_the_route_target(app: Application) -> laravel::Result<()> {
    register(
        Flow::new().of([Step::new("Setup")
            .route(setup, Vec::<(String, String)>::new())
            .complete_if(pending())]),
    )
    .await?;
    let user = common::user("Ada").await?;
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to_route(setup, Vec::<(String, String)>::new());
    app.get("/setup").acting_as(&user).await.assert_ok();
    Ok(())
}

#[laravel::test(app = create)]
async fn route_parameters_are_fixed_or_read_from_the_user(app: Application) -> laravel::Result<()> {
    register(Flow::new().of([Step::new("Team").route(team, [("team", "5")]).complete_if(pending())])).await?;
    let user = common::user("Ada").await?;
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/teams/5");
    app.get("/teams/5").acting_as(&user).await.assert_ok();

    register(
        Flow::new().of([Step::new("Team")
            .route_with(team, |user: Option<&User>| {
                vec![("team".to_owned(), user.map_or_default(|user| user.id.to_string()))]
            })
            .complete_if(pending())]),
    )
    .await?;
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/teams/{}", user.id));
    Ok(())
}

#[laravel::test(app = create)]
async fn a_route_missing_its_parameters_passes_through(app: Application) -> laravel::Result<()> {
    register(
        Flow::new().of([Step::new("Team")
            .route(team, Vec::<(String, String)>::new())
            .complete_if(pending())]),
    )
    .await?;
    let user = common::user("Ada").await?;
    app.get("/dashboard").acting_as(&user).await.assert_ok();
    Ok(())
}

#[laravel::test(app = create)]
async fn a_complete_or_missing_flow_passes(app: Application) -> laravel::Result<()> {
    let user = common::user("Ada").await?;
    app.get("/dashboard").acting_as(&user).await.assert_ok();

    register(Flow::new().of([Step::new("Card").url("/billing/setup")])).await?;
    app.get("/dashboard").acting_as(&user).await.assert_ok();
    Ok(())
}

#[laravel::test(app = create)]
async fn a_step_without_a_target_passes(app: Application) -> laravel::Result<()> {
    register(Flow::new().of([Step::new("Card").action("open-modal").complete_if(pending())])).await?;
    let user = common::user("Ada").await?;
    app.get("/dashboard").acting_as(&user).await.assert_ok();

    register(Flow::new().of([Step::new("Card").complete_if(pending())])).await?;
    app.get("/dashboard").acting_as(&user).await.assert_ok();
    Ok(())
}

#[laravel::test(app = create)]
async fn a_path_like_action_is_a_target_too(app: Application) -> laravel::Result<()> {
    register(Flow::new().of([Step::new("Card").action("/billing/setup").complete_if(pending())])).await?;
    let user = common::user("Ada").await?;
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/billing/setup");
    app.get("/billing/setup/").acting_as(&user).await.assert_ok();
    Ok(())
}

#[laravel::test(app = create)]
async fn absolute_targets_compare_by_host_and_path(app: Application) -> laravel::Result<()> {
    let user = common::user("Ada").await?;
    let local = laravel::url::to("/billing/setup?from=mail");
    register(Flow::new().of([Step::new("Card").url(local.clone()).complete_if(pending())])).await?;
    app.get("/billing/setup").acting_as(&user).await.assert_ok();
    app.get("/dashboard").acting_as(&user).await.assert_redirect_to(local);

    register(
        Flow::new().of([Step::new("Card")
            .url("https://pay.example.com/billing/setup")
            .complete_if(pending())]),
    )
    .await?;
    app.get("/billing/setup")
        .acting_as(&user)
        .await
        .assert_redirect_to("https://pay.example.com/billing/setup");
    Ok(())
}

#[laravel::test(app = create)]
async fn a_different_path_is_not_the_target(app: Application) -> laravel::Result<()> {
    register(Flow::new().of([Step::new("Card").url("/billing").complete_if(pending())])).await?;
    let user = common::user("Ada").await?;
    app.get("/billing/setup")
        .acting_as(&user)
        .await
        .assert_redirect_to("/billing");
    Ok(())
}

#[laravel::test(app = create)]
async fn optional_steps_never_trap_the_user(app: Application) -> laravel::Result<()> {
    register(Flow::new().of([
        Step::new("Tour").optional().url("/setup").complete_if(pending()),
        Step::new("Tip").optional().complete_if(pending()),
        Step::new("Card").url("/billing/setup").complete_if(pending()),
    ]))
    .await?;
    let user = common::user("Ada").await?;
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/billing/setup");
    Ok(())
}

#[laravel::test(app = create)]
async fn the_middleware_flow_key_wins_over_the_resolver(app: Application) -> laravel::Result<()> {
    let api = onboarding().await?;
    api.register(
        "admin",
        Flow::new().of([Step::new("Admin").url("/setup").complete_if(pending())]),
    );
    api.register(
        "other",
        Flow::new().of([Step::new("Other").url("/billing/setup").complete_if(pending())]),
    );
    api.resolve_using(Arc::new(|_| Some("other".to_owned())));
    let user = common::user("Ada").await?;
    app.get("/admin").acting_as(&user).await.assert_redirect_to("/setup");
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/billing/setup");
    Ok(())
}

#[laravel::test(app = create)]
async fn a_bound_flow_redirects_to_its_route(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let user = common::user("Ada").await?;
    register(Flow::new().of([Step::new("Team").route(team, [("team", "7")]).complete_if(pending())])).await?;
    let flow = onboarding()
        .await?
        .for_subject(Some(&Subject::of(&user)), None)
        .await?
        .unwrap_or_else(|| panic!("no flow"));
    assert!(
        flow.redirect_target()
            .is_some_and(|target| target.ends_with("/teams/7"))
    );
    assert!(flow.redirect_to_current_step().is_some());
    assert!(flow.steps()[0].step().has_route());
    Ok(())
}
