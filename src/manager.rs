//! The contract's implementation (PHP `OnboardingManager`).

use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use package_toolkit_for_rust_laravel::async_trait;

use crate::actions::{ChooseFlow, CollectCompletions, DismissStep, EvaluateFlow};
use crate::bound::BoundFlow;
use crate::contract::{OnboardingApi, Resolver};
use crate::flow::Flow;
use crate::store::OnboardingStore;
use crate::subject::Subject;

/// The default flow's key.
pub const DEFAULT_FLOW: &str = "default";

/// The registry state of one application.
#[derive(Clone)]
pub(crate) struct Registry {
    pub(crate) flows: Vec<(String, Flow)>,
    pub(crate) resolver: Option<Resolver>,
    pub(crate) store: Option<Arc<dyn OnboardingStore>>,
    pub(crate) default_key: String,
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            flows: Vec::new(),
            resolver: None,
            store: None,
            default_key: DEFAULT_FLOW.to_owned(),
        }
    }
}

impl Registry {
    pub(crate) fn find(&self, key: &str) -> Option<Flow> {
        self.flows
            .iter()
            .find(|(registered, _)| registered == key)
            .map(|(_, flow)| flow.clone())
    }

    fn insert(&mut self, key: &str, flow: Flow) {
        match self.flows.iter_mut().find(|(registered, _)| registered == key) {
            Some((_, registered)) => *registered = flow,
            None => self.flows.push((key.to_owned(), flow)),
        }
    }
}

/// Whether `error` is the container's "nothing registered" answer for the store (it has no
/// public "is bound" check; the text is the framework's `unregistered` message).
fn is_unregistered(error: &laravel::Error) -> bool {
    let name = std::any::type_name::<dyn OnboardingStore>();
    error.to_string().starts_with(&format!("there's no `{name}` service"))
}

/// The package's API: a per-application flow registry, and thin methods that run an action
/// each. Inject it, or use [`onboarding()`](crate::onboarding).
#[derive(Default)]
pub struct OnboardingManager {
    registry: RwLock<Registry>,
}

impl std::fmt::Debug for OnboardingManager {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let registry = self.read();
        formatter
            .debug_struct("OnboardingManager")
            .field("flows", &registry.flows.iter().map(|(key, _)| key).collect::<Vec<_>>())
            .field("default_key", &registry.default_key)
            .finish_non_exhaustive()
    }
}

impl OnboardingManager {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// A registry holding `api`'s flows, resolver and default key (how the fake starts).
    pub fn adopting(api: &dyn OnboardingApi) -> Self {
        let manager = Self::new();
        {
            let mut registry = manager.write();
            registry.flows = api.all();
            registry.resolver = api.resolver();
            registry.default_key = api.default_key();
        }
        manager
    }

    pub(crate) fn read(&self) -> RwLockReadGuard<'_, Registry> {
        self.registry.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Registry> {
        self.registry.write().unwrap_or_else(PoisonError::into_inner)
    }

    async fn bound(&self, flow: Option<Flow>, subject: Option<&Subject>) -> laravel::Result<Option<BoundFlow>> {
        match flow {
            Some(flow) => Ok(Some(self.bind(&flow, subject).await?)),
            None => Ok(None),
        }
    }
}

#[async_trait]
impl OnboardingApi for OnboardingManager {
    fn register(&self, key: &str, flow: Flow) {
        self.write().insert(key, flow);
    }

    fn register_default(&self, flow: Flow) {
        let mut registry = self.write();
        let key = registry.default_key.clone();
        registry.insert(&key, flow);
    }

    fn default_key(&self) -> String {
        self.read().default_key.clone()
    }

    fn set_default_key(&self, key: &str) {
        key.clone_into(&mut self.write().default_key);
    }

    fn find(&self, key: &str) -> Option<Flow> {
        self.read().find(key)
    }

    fn has(&self, key: &str) -> bool {
        self.read().flows.iter().any(|(registered, _)| registered == key)
    }

    fn forget(&self, key: &str) {
        self.write().flows.retain(|(registered, _)| registered != key);
    }

    fn flush(&self) {
        let mut registry = self.write();
        registry.flows.clear();
        registry.resolver = None;
    }

    fn all(&self) -> Vec<(String, Flow)> {
        self.read().flows.clone()
    }

    fn resolve_using(&self, resolver: Resolver) {
        self.write().resolver = Some(resolver);
    }

    fn resolver(&self) -> Option<Resolver> {
        self.read().resolver.clone()
    }

    fn use_store(&self, store: Arc<dyn OnboardingStore>) {
        self.write().store = Some(store);
    }

    async fn store(&self) -> laravel::Result<Option<Arc<dyn OnboardingStore>>> {
        let explicit = self.read().store.clone();
        if explicit.is_some() {
            return Ok(explicit);
        }
        // PHP: `bound(OnboardingStore::class) ? make(...) : null`. Only "not registered" is no
        // store; a registered store whose factory fails is the caller's error. Outside a running
        // application there is no container, so no store either.
        if !package_toolkit_for_rust_laravel::app::is_running() {
            return Ok(None);
        }
        match laravel::resolve::<dyn OnboardingStore>().await {
            Ok(store) => Ok(Some(Arc::from(store))),
            Err(error) if is_unregistered(&error) => Ok(None),
            Err(error) => Err(error),
        }
    }

    async fn bind(&self, flow: &Flow, subject: Option<&Subject>) -> laravel::Result<BoundFlow> {
        EvaluateFlow::new().execute(flow, subject, self.store().await?).await
    }

    async fn for_subject(&self, subject: Option<&Subject>, key: Option<&str>) -> laravel::Result<Option<BoundFlow>> {
        let flow = ChooseFlow::new().execute(&self.registry, subject, key, None);
        self.bound(flow, subject).await
    }

    async fn resolve_for(
        &self,
        subject: Option<&Subject>,
        fallback: Option<&str>,
    ) -> laravel::Result<Option<BoundFlow>> {
        let flow = ChooseFlow::new().execute(&self.registry, subject, None, fallback);
        self.bound(flow, subject).await
    }

    async fn dismiss_step(&self, flow: &BoundFlow, step: &str) -> laravel::Result<()> {
        DismissStep::new()
            .execute(flow, step, self.store().await?.as_ref())
            .await?;
        Ok(())
    }

    async fn record(&self, flow: &BoundFlow, key: Option<&str>) -> laravel::Result<()> {
        let completions = CollectCompletions::new()
            .execute(flow, key, self.store().await?.as_ref())
            .await?;
        for event in completions.steps {
            laravel::event::dispatch(event).await?;
        }
        if let Some(event) = completions.flow {
            laravel::event::dispatch(event).await?;
        }
        Ok(())
    }
}
