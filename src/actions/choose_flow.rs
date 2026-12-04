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
    // Kept as an action method so it reads like every other use case.
    #[allow(clippy::unused_self, clippy::trivially_copy_pass_by_ref)]
    pub(crate) fn execute(
        &self,
        registry: &Registry,
        subject: Option<&Subject>,
        key: Option<&str>,
        fallback: Option<&str>,
    ) -> Option<Flow> {
        if let Some(key) = key {
            return registry.find(key);
        }
        if let Some(resolver) = &registry.resolver
            && let Some(chosen) = resolver(subject)
            && let Some(flow) = registry.find(&chosen)
        {
            return Some(flow);
        }
        registry.find(fallback.unwrap_or(&registry.default_key))
    }
}
