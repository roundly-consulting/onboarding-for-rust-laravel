//! The package's API (the PHP `Onboarding` facade's surface).

use std::sync::Arc;

use package_toolkit_for_rust_laravel::async_trait;

use crate::bound::BoundFlow;
use crate::fake::Recorded;
use crate::flow::Flow;
use crate::store::OnboardingStore;
use crate::subject::Subject;

/// Maps a subject to the key of the flow it should use (`None`: no opinion).
pub type Resolver = Arc<dyn Fn(Option<&Subject>) -> Option<String> + Send + Sync>;

/// Everything the package offers an application: the flow registry, the resolver that picks a
/// subject's flow, the persistence store, and the reads and writes on a flow.
///
/// Resolve it with [`onboarding()`](crate::onboarding); a test swaps in
/// [`OnboardingFake`](crate::OnboardingFake).
#[async_trait]
pub trait OnboardingApi: Send + Sync {
    /// Registers `flow` under `key`, replacing a flow registered there.
    fn register(&self, key: &str, flow: Flow);

    /// Registers `flow` under the default key.
    fn register_default(&self, flow: Flow);

    /// The default flow's key (`default`).
    fn default_key(&self) -> String;

    /// Changes the default flow's key (PHP's static `$default`), for this application.
    fn set_default_key(&self, key: &str);

    /// The registered flow definition under `key`.
    fn find(&self, key: &str) -> Option<Flow>;

    /// Whether a flow is registered under `key`.
    fn has(&self, key: &str) -> bool;

    /// Removes the flow under `key`.
    fn forget(&self, key: &str);

    /// Removes every flow and the resolver.
    fn flush(&self);

    /// Every registered flow with its key, in registration order.
    fn all(&self) -> Vec<(String, Flow)>;

    /// Sets the callback that maps a subject to its flow's key.
    fn resolve_using(&self, resolver: Resolver);

    /// The resolver, if one is set.
    fn resolver(&self) -> Option<Resolver>;

    /// Persists dismissals and reads completions through `store`. Without one, the API uses an
    /// `Arc<dyn OnboardingStore>` bound in the container, and is stateless when neither exists.
    fn use_store(&self, store: Arc<dyn OnboardingStore>);

    /// The store in use: the one given to [`use_store`](Self::use_store), else the container's
    /// (`None` when none is registered).
    ///
    /// # Errors
    ///
    /// When a registered store fails to build.
    async fn store(&self) -> laravel::Result<Option<Arc<dyn OnboardingStore>>>;

    /// Whether a store is configured.
    ///
    /// # Errors
    ///
    /// When a registered store fails to build.
    async fn has_store(&self) -> laravel::Result<bool> {
        Ok(self.store().await?.is_some())
    }

    /// Reads any flow for `subject` with the API's store.
    ///
    /// # Errors
    ///
    /// When the store fails.
    async fn bind(&self, flow: &Flow, subject: Option<&Subject>) -> laravel::Result<BoundFlow>;

    /// The flow for `subject`: `key`'s, or without a key the resolver's choice, falling back
    /// to the default flow. `None` when there is no such flow.
    ///
    /// # Errors
    ///
    /// When the store fails.
    async fn for_subject(&self, subject: Option<&Subject>, key: Option<&str>) -> laravel::Result<Option<BoundFlow>>;

    /// The flow that applies to `subject`: the resolver's choice when it names a registered
    /// flow, otherwise `fallback`'s (the default key's when `None`).
    ///
    /// # Errors
    ///
    /// When the store fails.
    async fn resolve_for(
        &self,
        subject: Option<&Subject>,
        fallback: Option<&str>,
    ) -> laravel::Result<Option<BoundFlow>>;

    /// Dismisses an optional, dismissible step of `flow` for its subject: the path every
    /// dismissal takes, so a fake sees them all. A no-op for any other step and without a store.
    ///
    /// # Errors
    ///
    /// When the store fails.
    async fn dismiss_step(&self, flow: &BoundFlow, step: &str) -> laravel::Result<()>;

    /// Announces `flow`'s completions (see [`BoundFlow::record`]).
    ///
    /// # Errors
    ///
    /// When the store or a listener fails.
    async fn record(&self, flow: &BoundFlow, key: Option<&str>) -> laravel::Result<()>;

    /// What a fake recorded, so a new fake keeps it.
    #[doc(hidden)]
    fn recorded(&self) -> Option<Recorded> {
        None
    }
}
