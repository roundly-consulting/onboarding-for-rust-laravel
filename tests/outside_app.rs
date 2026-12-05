//! Outside a running application the helper returns an error instead of panicking, and a manager
//! built by hand has no store rather than panicking on the container.

use onboarding_for_rust_laravel::{OnboardingApi, OnboardingManager, onboarding};
use package_toolkit_for_rust_laravel::app::NoApplication;

#[tokio::test]
async fn the_helper_errors_outside_an_application() {
    let Err(error) = onboarding().await else {
        panic!("onboarding() outside an application must fail");
    };
    assert!(error.downcast_ref::<NoApplication>().is_some());
}

#[tokio::test]
async fn a_manager_outside_an_application_has_no_store() -> laravel::Result<()> {
    let manager = OnboardingManager::default();
    assert!(manager.store().await?.is_none());
    assert!(!manager.has_store().await?);
    Ok(())
}
