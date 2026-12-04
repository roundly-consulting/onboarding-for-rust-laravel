use std::sync::Arc;

use crate::bound::BoundFlow;
use crate::data::Completions;
use crate::events::FlowCompleted;
use crate::events::StepCompleted;
use crate::store::OnboardingStore;

/// Works out what [`BoundFlow::record`](crate::BoundFlow::record) announces (PHP `Flow::record`).
#[derive(Debug, Clone, Copy, Default)]
pub struct CollectCompletions;

impl CollectCompletions {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// The events for `flow`: `StepCompleted` for every complete visible step (or only `key`)
    /// that `store` doesn't already report as completed, and `FlowCompleted` when the flow is
    /// complete and either no key was given or the announced step is required.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn execute(
        &self,
        flow: &BoundFlow,
        key: Option<&str>,
        store: Option<&Arc<dyn OnboardingStore>>,
    ) -> laravel::Result<Completions> {
        let subject = flow.subject();
        let reference = subject.map(|subject| subject.reference().clone());

        let mut steps = Vec::new();
        let mut announced_required = false;
        for step in flow.steps() {
            let step_key = step.key();
            if !step.is_completed() || key.is_some_and(|key| key != step_key) {
                continue;
            }
            if let Some(store) = store
                && store.completed_at(subject, &step_key).await?.is_some()
            {
                continue;
            }
            announced_required |= step.is_required();
            steps.push(StepCompleted {
                step: step.to_data(),
                subject: reference.clone(),
            });
        }

        let finishes = key.is_none() || announced_required;
        let flow = (finishes && flow.is_completed()).then(|| FlowCompleted {
            flow: flow.to_data(),
            subject: reference,
        });

        Ok(Completions { steps, flow })
    }
}
