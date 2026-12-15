use std::sync::{PoisonError, RwLock};

use crate::flow::Flow;
use crate::manager::Registry;
use crate::subject::Subject;

/// Picks the flow for a subject (PHP `OnboardingManager::for` / `resolveFor`).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ChooseFlow;

impl ChooseFlow {
    pub(crate) fn new() -> Self {
        Self
    }

    /// With `key`, that flow. Without one, the resolver's choice when it names a registered
    /// flow, else the `fallback` key's flow (the default key's when `None`).
    ///
    /// The resolver runs with the registry unlocked: a resolver that registers a flow, or asks
    /// the manager anything, would otherwise wait on the lock it holds.
    // Kept as an action method so it reads like every other use case.
    #[allow(clippy::unused_self, clippy::trivially_copy_pass_by_ref)]
    pub(crate) fn execute(
        &self,
        registry: &RwLock<Registry>,
        subject: Option<&Subject>,
        key: Option<&str>,
        fallback: Option<&str>,
    ) -> Option<Flow> {
        let read = || registry.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(key) = key {
            return read().find(key);
        }
        let resolver = read().resolver.clone();
        if let Some(resolver) = resolver
            && let Some(chosen) = resolver(subject)
            && let Some(flow) = read().find(&chosen)
        {
            return Some(flow);
        }
        let registry = read();
        registry.find(fallback.unwrap_or(&registry.default_key))
    }
}
