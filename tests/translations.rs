//! Step copy that names a translation line resolves to it.

use laravel::embed::Embedded;
use onboarding_for_rust_laravel::{Flow, Step};
use package_toolkit_for_rust_laravel::translation;

static LANG: Embedded = laravel::embed!("tests/lang");

/// Every test registers the lines itself, so none depends on another running first.
fn lines() {
    translation::register("onboarding-test", &LANG);
}

#[tokio::test]
async fn a_key_with_a_line_is_translated() -> laravel::Result<()> {
    lines();
    let step = Step::new("onboarding-test::steps.photo").cta("onboarding-test::steps.photo_cta");
    assert_eq!(step.resolved_title().as_deref(), Some("Upload a photo"));
    assert_eq!(step.resolved_cta().as_deref(), Some("Upload now"));

    let flow = Flow::from(vec![step]).bind(None).await?;
    let data = flow.to_data();
    assert_eq!(data.steps[0].title.as_deref(), Some("Upload a photo"));
    assert_eq!(data.steps[0].key, "onboarding-teststepsphoto");
    Ok(())
}

#[tokio::test]
async fn translatable_false_keeps_the_key() {
    lines();
    let step = Step::new("onboarding-test::steps.photo").translatable(false);
    assert_eq!(step.resolved_title().as_deref(), Some("onboarding-test::steps.photo"));
}
