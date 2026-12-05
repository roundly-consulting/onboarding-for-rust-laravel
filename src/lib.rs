//! Onboarding for Laravel Rust: define and track multiple onboarding flows.
//!
//! A [`Flow`] is an ordered list of [`Step`]s, each complete (or excluded) for a subject when
//! its check says so. Read a flow for a host model and you get a [`BoundFlow`]: its visible
//! steps, the step to resume on, progress, sections and a redirect target. Optional steps never
//! block completion; dismissible ones can be dismissed away through a host-provided
//! [`OnboardingStore`]. [`BoundFlow::record`] announces [`StepCompleted`] and
//! [`FlowCompleted`], and [`RequireOnboarding`] sends unfinished users to their next step. The
//! Rust twin of `onboarding-for-laravel`: the same rules and wire format.
//!
//! The public API comes in three layers that run the same code:
//!
//! - [`onboarding()`]: the facade stand-in, resolving the [`OnboardingApi`] contract from the
//!   container (a test can swap in [`OnboardingFake`]); the [`GetsOnboarded`] trait for host
//!   models builds on it;
//! - [`OnboardingManager`]: the contract's implementation, for dependency injection;
//! - [`actions`]: the use cases themselves.
//!
//! Register [`OnboardingServiceProvider`] in your application:
//!
//! ```ignore
//! Application::configure().with_providers(|providers| {
//!     providers.add(onboarding_for_rust_laravel::OnboardingServiceProvider);
//! });
//! ```

use laravel::container::Inject;

pub mod actions;
mod bound;
/// The `onboarding:list` console command.
pub mod commands;
mod contract;
pub mod data;
mod events;
mod fake;
mod flow;
mod manager;
mod middleware;
mod provider;
mod step;
mod store;
mod subject;
mod traits;

pub use bound::{BoundFlow, BoundStep};
pub use contract::{OnboardingApi, Resolver};
pub use data::{FlowData, SectionData, StepData};
pub use events::{FlowCompleted, StepCompleted};
pub use fake::{Dismissal, OnboardingFake, Recorded};
pub use flow::{Flow, UNGROUPED_SECTION};
pub use manager::{DEFAULT_FLOW, OnboardingManager};
pub use middleware::RequireOnboarding;
pub use package_toolkit_for_rust_laravel::async_trait;
pub use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey};
pub use provider::OnboardingServiceProvider;
pub use step::Step;
pub use store::{InMemoryOnboardingStore, OnboardingStore};
pub use subject::Subject;
pub use traits::GetsOnboarded;

/// The package's API, as registered in the container: the manager, or a fake in tests.
///
/// # Errors
///
/// [`NoApplication`](package_toolkit_for_rust_laravel::app::NoApplication) outside a running
/// application, or when the provider isn't registered.
pub async fn onboarding() -> laravel::Result<Inject<dyn OnboardingApi>> {
    package_toolkit_for_rust_laravel::app::resolve::<dyn OnboardingApi>().await
}
