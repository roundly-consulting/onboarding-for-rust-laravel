//! The service provider.

use std::sync::Arc;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::contract::OnboardingApi;
use crate::manager::OnboardingManager;

/// Registers the package: the API (an empty flow registry) and the `onboarding:list` command.
/// The package ships no config, migrations or translations. Register flows from your own
/// provider's `boot`, or anywhere through [`onboarding()`](crate::onboarding).
#[derive(Debug, Clone, Copy, Default)]
pub struct OnboardingServiceProvider;

impl ServiceProvider for OnboardingServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        package_toolkit_for_rust_laravel::configure(config, env);
    }

    fn register(&self, app: &mut Registrar) {
        app.discover(env!("CARGO_CRATE_NAME"));
        app.instance_as(Arc::new(OnboardingManager::new()) as Arc<dyn OnboardingApi>);
    }
}
