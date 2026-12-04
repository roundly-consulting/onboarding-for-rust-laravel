use std::sync::Arc;

use crate::bound::{BoundFlow, BoundStep};
use crate::flow::Flow;
use crate::store::OnboardingStore;
use crate::subject::Subject;

/// Reads a flow for a subject: runs every step's exclusion and completion check once, and asks
/// the store which optional, dismissible steps the subject dismissed.
#[derive(Debug, Clone, Copy, Default)]
pub struct EvaluateFlow;

impl EvaluateFlow {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// The flow as read for `subject`, with `store`'s dismissals (none without a store).
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn execute(
        &self,
        flow: &Flow,
        subject: Option<&Subject>,
        store: Option<Arc<dyn OnboardingStore>>,
    ) -> laravel::Result<BoundFlow> {
        let mut steps = Vec::with_capacity(flow.steps.len());
        for step in flow.ordered() {
            let excluded = step.is_excluded_for(subject).await;
            // Only an optional, dismissible step is ever dismissed away (PHP `isDismissedStep`).
            let dismissed = match &store {
                Some(store) if step.optional && step.dismissible && !excluded => {
                    store.is_dismissed(subject, &step.step_key()).await?
                }
                _ => false,
            };
            let completed = step.is_completed_for(subject).await;
            steps.push(BoundStep {
                step: step.clone(),
                completed,
                excluded,
                dismissed,
            });
        }

        Ok(BoundFlow {
            flow: flow.clone(),
            subject: subject.cloned(),
            store,
            steps,
        })
    }
}
