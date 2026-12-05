use std::sync::Arc;

use crate::bound::BoundFlow;
use crate::store::OnboardingStore;

/// Dismisses a step of a flow for the flow's subject.
#[derive(Debug, Clone, Copy, Default)]
pub struct DismissStep;

impl DismissStep {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// Records the dismissal of the visible, optional, dismissible step `key` in `store`, and
    /// returns its key. `None` when nothing was written: an unknown, required or
    /// non-dismissible step, or no store.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn execute(
        &self,
        flow: &BoundFlow,
        key: &str,
        store: Option<&Arc<dyn OnboardingStore>>,
    ) -> laravel::Result<Option<String>> {
        let Some(step) = flow.step(key) else {
            return Ok(None);
        };
        // Only an optional step can be dismissed away (the flow hides nothing else).
        if !step.is_optional() || !step.step().is_dismissible() {
            return Ok(None);
        }

        let Some(store) = store else {
            return Ok(None);
        };
        let key = step.key();
        store.mark_dismissed(flow.subject(), &key).await?;
        Ok(Some(key))
    }
}
