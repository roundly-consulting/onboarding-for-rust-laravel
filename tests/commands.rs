//! `onboarding:list`.

mod common;

use laravel::testing::prelude::*;
use onboarding_for_rust_laravel::{Flow, Step, Subject, onboarding};

#[laravel::test(app = common::create)]
async fn it_says_when_no_flow_is_registered(app: Application) -> laravel::Result<()> {
    app.command("onboarding:list")
        .await
        .assert_successful()
        .assert_error_output_contains("No onboarding flows are registered.");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_lists_every_flow(app: Application) -> laravel::Result<()> {
    let api = onboarding().await?;
    api.register(
        "profile",
        Flow::titled("Profile").of([
            Step::new("Photo").complete_if(|_: Option<&Subject>| true),
            Step::new("Bio").complete_if(|_: Option<&Subject>| false),
            Step::new("Tour").optional().complete_if(|_: Option<&Subject>| false),
        ]),
    );
    api.register("untitled", Flow::new().of([Step::new("Only")]));
    app.command("onboarding:list")
        .await
        .assert_successful()
        .assert_output_contains("Percentage")
        .assert_output_contains("profile")
        .assert_output_contains("33.33%")
        .assert_output_contains("untitled")
        .assert_output_contains("—")
        .assert_output_contains("100.00%");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_inspects_one_flow(app: Application) -> laravel::Result<()> {
    onboarding().await?.register(
        "profile",
        Flow::titled("Profile").of([
            Step::new("Photo").key("photo").complete_if(|_: Option<&Subject>| true),
            Step::new("Tour").optional().complete_if(|_: Option<&Subject>| false),
            Step::default().key("untitled"),
        ]),
    );
    app.command("onboarding:list profile")
        .await
        .assert_successful()
        .assert_output_contains("Optional")
        .assert_output_contains("photo")
        .assert_output_contains("yes")
        .assert_output_contains("no")
        .assert_output_contains("untitled");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn an_unknown_flow_fails(app: Application) -> laravel::Result<()> {
    app.command("onboarding:list missing")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("No onboarding flow registered under [missing].");
    Ok(())
}
