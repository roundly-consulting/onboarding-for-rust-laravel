//! A flow evaluated for a subject (PHP's `Flow` after `for($subject)`).

use std::fmt;
use std::sync::Arc;

use laravel::http::{IntoResponse, Redirect, Response};
use laravel::time::Timestamp;

use crate::data::{self, FlowData, SectionData, StepData};
use crate::flow::{Flow, UNGROUPED_SECTION};
use crate::step::Step;
use crate::store::OnboardingStore;
use crate::subject::Subject;

/// One step as evaluated for the flow's subject.
#[derive(Debug, Clone)]
pub struct BoundStep {
    pub(crate) step: Step,
    pub(crate) completed: bool,
    pub(crate) excluded: bool,
    pub(crate) dismissed: bool,
}

impl BoundStep {
    /// The step definition.
    pub fn step(&self) -> &Step {
        &self.step
    }

    /// The step's key.
    pub fn key(&self) -> String {
        self.step.step_key()
    }

    /// The raw title.
    pub fn title(&self) -> Option<&str> {
        self.step.title.as_deref()
    }

    /// The raw call to action.
    pub fn cta(&self) -> Option<&str> {
        self.step.cta.as_deref()
    }

    /// The free-form action.
    pub fn action(&self) -> Option<&str> {
        self.step.action.as_deref()
    }

    /// Whether the step is complete for the subject.
    pub fn is_completed(&self) -> bool {
        self.completed
    }

    /// Whether the step is incomplete for the subject.
    pub fn is_not_completed(&self) -> bool {
        !self.completed
    }

    /// Whether the step is excluded for the subject.
    pub fn is_excluded(&self) -> bool {
        self.excluded
    }

    /// Whether the step was dismissed away: optional, dismissible and dismissed in the store.
    pub fn is_dismissed(&self) -> bool {
        self.dismissed
    }

    /// Whether the step is optional.
    pub fn is_optional(&self) -> bool {
        self.step.optional
    }

    /// Whether the step is required.
    pub fn is_required(&self) -> bool {
        !self.step.optional
    }

    /// The title, translation keys resolved.
    pub fn resolved_title(&self) -> Option<String> {
        self.step.resolved_title()
    }

    /// The call to action, translation keys resolved.
    pub fn resolved_cta(&self) -> Option<String> {
        self.step.resolved_cta()
    }

    /// The step as data.
    pub fn to_data(&self) -> StepData {
        StepData {
            key: self.key(),
            title: self.resolved_title(),
            cta: self.resolved_cta(),
            action: self.step.action.clone(),
            is_completed: self.completed,
            is_optional: self.step.optional,
            meta: self.step.meta.clone(),
            group: self.step.group.clone(),
        }
    }

    fn is_visible(&self) -> bool {
        !self.excluded && !self.dismissed
    }
}

/// A flow read for one subject: every check ran once, so the reads below are consistent and
/// cheap. [`refresh`](Self::refresh) reads again.
#[derive(Clone)]
pub struct BoundFlow {
    pub(crate) flow: Flow,
    pub(crate) subject: Option<Subject>,
    pub(crate) store: Option<Arc<dyn OnboardingStore>>,
    pub(crate) steps: Vec<BoundStep>,
}

impl fmt::Debug for BoundFlow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BoundFlow")
            .field("title", &self.flow.title)
            .field("subject", &self.subject)
            .field("store", &self.store.is_some())
            .field("steps", &self.steps)
            .finish()
    }
}

impl BoundFlow {
    /// The flow definition.
    pub fn flow(&self) -> &Flow {
        &self.flow
    }

    /// The title.
    pub fn title(&self) -> Option<&str> {
        self.flow.title.as_deref()
    }

    /// The subject the flow was read for.
    pub fn subject(&self) -> Option<&Subject> {
        self.subject.as_ref()
    }

    /// The store the flow read dismissals from, if any.
    pub fn store(&self) -> Option<&Arc<dyn OnboardingStore>> {
        self.store.as_ref()
    }

    /// Every step in order, excluded and dismissed ones included.
    pub fn all(&self) -> &[BoundStep] {
        &self.steps
    }

    /// The visible steps: neither excluded nor dismissed away.
    pub fn steps(&self) -> Vec<&BoundStep> {
        self.steps.iter().filter(|step| step.is_visible()).collect()
    }

    /// The visible required steps.
    pub fn required_steps(&self) -> Vec<&BoundStep> {
        self.steps().into_iter().filter(|step| step.is_required()).collect()
    }

    /// The visible optional steps.
    pub fn optional_steps(&self) -> Vec<&BoundStep> {
        self.steps().into_iter().filter(|step| step.is_optional()).collect()
    }

    /// The visible step with `key`.
    pub fn step(&self, key: &str) -> Option<&BoundStep> {
        self.steps().into_iter().find(|step| step.key() == key)
    }

    /// Whether a visible step has `key`.
    pub fn has_step(&self, key: &str) -> bool {
        self.step(key).is_some()
    }

    /// Whether no step is visible.
    pub fn is_empty(&self) -> bool {
        self.steps().is_empty()
    }

    /// The number of visible steps.
    pub fn count(&self) -> usize {
        self.steps().len()
    }

    /// The number of complete visible steps.
    pub fn completed_count(&self) -> usize {
        self.steps().iter().filter(|step| step.completed).count()
    }

    /// Whether any visible step is complete.
    pub fn is_started(&self) -> bool {
        self.completed_count() > 0
    }

    /// Whether the flow isn't complete.
    pub fn is_in_progress(&self) -> bool {
        !self.is_completed()
    }

    /// Whether every visible required step is complete. Optional steps never block.
    pub fn is_completed(&self) -> bool {
        self.required_steps().iter().all(|step| step.completed)
    }

    /// The first incomplete visible step: the one to resume on.
    pub fn current_step(&self) -> Option<&BoundStep> {
        self.steps().into_iter().find(|step| !step.completed)
    }

    /// The zero-based index of the current step among the visible ones.
    pub fn current_step_index(&self) -> Option<usize> {
        self.steps().iter().position(|step| !step.completed)
    }

    /// The one-based position ("step 3"), capped at the visible step count.
    pub fn position(&self) -> usize {
        (self.completed_count() + 1).min(self.count().max(1))
    }

    /// Completion across the visible steps, optional ones included. An empty flow is `100.0`.
    pub fn percentage_completed(&self) -> f64 {
        let steps = self.steps();
        let done = steps.iter().filter(|step| step.completed).count();
        data::percentage(done, steps.len()).unwrap_or(100.0)
    }

    /// Completion across the required steps only. No required step means `100.0`.
    pub fn required_percentage_completed(&self) -> f64 {
        let steps = self.required_steps();
        let done = steps.iter().filter(|step| step.completed).count();
        data::percentage(done, steps.len()).unwrap_or(100.0)
    }

    /// The visible steps grouped by section, in the order each group first appears. Steps
    /// without a group are in [`UNGROUPED_SECTION`].
    pub fn sections(&self) -> Vec<SectionData> {
        let mut groups: Vec<(String, Vec<&BoundStep>)> = Vec::new();
        for step in self.steps() {
            let group = step.step.group.clone().unwrap_or_else(|| UNGROUPED_SECTION.to_owned());
            match groups.iter_mut().find(|(key, _)| *key == group) {
                Some((_, steps)) => steps.push(step),
                None => groups.push((group, vec![step])),
            }
        }
        groups
            .into_iter()
            .map(|(key, steps)| {
                let done = steps.iter().filter(|step| step.completed).count();
                SectionData {
                    title: Some(key.clone()),
                    key,
                    percentage: data::percentage(done, steps.len()).unwrap_or(100.0),
                    is_completed: steps
                        .iter()
                        .filter(|step| step.is_required())
                        .all(|step| step.completed),
                    steps: steps.iter().map(|step| step.to_data()).collect(),
                }
            })
            .collect()
    }

    /// Alias of [`sections`](Self::sections).
    pub fn groups(&self) -> Vec<SectionData> {
        self.sections()
    }

    /// The section `key`.
    pub fn section(&self, key: &str) -> Option<SectionData> {
        self.sections().into_iter().find(|section| section.key == key)
    }

    /// The flow as data.
    pub fn to_data(&self) -> FlowData {
        let current = self.current_step().map(BoundStep::to_data);
        FlowData {
            title: self.flow.title.clone(),
            percentage: self.percentage_completed(),
            next_step: current.clone(),
            current_step: current,
            is_completed: self.is_completed(),
            steps: self.steps().into_iter().map(BoundStep::to_data).collect(),
        }
    }

    /// Where the current step sends the subject: its route's URL, else its `url`, else an
    /// `action` that is a URL or path. `None` without a current step or target. A route whose
    /// URL can't be built (a missing parameter) is reported and treated as no target.
    pub fn redirect_target(&self) -> Option<String> {
        self.current_step().and_then(|step| self.target_of(step))
    }

    /// A redirect to [`redirect_target`](Self::redirect_target).
    pub fn redirect_to_current_step(&self) -> Option<Response> {
        self.redirect_target()
            .map(|target| Redirect::to(target).into_response())
    }

    /// The redirect target of `step`, for this flow's subject.
    pub(crate) fn target_of(&self, step: &BoundStep) -> Option<String> {
        if let Some(route) = step.step.route_target() {
            laravel::context::Context::current()?;
            match route.url(self.subject.as_ref()) {
                Ok(url) => return Some(url),
                // Not mounted: the url or action instead (PHP checks `Route::has`).
                Err(error) if crate::step::is_unmounted(&error) => {}
                Err(error) => {
                    laravel::report(error);
                    return None;
                }
            }
        }
        step.step
            .url
            .as_deref()
            .or(step.step.action.as_deref())
            .filter(|target| is_redirectable(target))
            .map(str::to_owned)
    }

    /// Reads the flow again (checks and store), for the same subject.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn refresh(&mut self) -> laravel::Result<()> {
        *self = crate::actions::EvaluateFlow::new()
            .execute(&self.flow, self.subject.as_ref(), self.store.clone())
            .await?;
        Ok(())
    }

    /// Dismisses the optional, dismissible step `key` for the subject (through the API, so a
    /// fake sees it), then reads the flow again. A no-op for a required, non-dismissible or
    /// unknown step, and without a store.
    ///
    /// # Errors
    ///
    /// When the API isn't registered or the store fails.
    pub async fn dismiss(&mut self, key: &str) -> laravel::Result<()> {
        crate::onboarding().await?.dismiss_step(self, key).await?;
        self.refresh().await
    }

    /// Announces the flow's current state (through the API): `StepCompleted` for each complete
    /// visible step the store hasn't recorded as completed, then `FlowCompleted` when the flow
    /// is complete. With a key, only that step, and `FlowCompleted` only when announcing it
    /// (a required step) finishes the flow. Reads never announce; only this does.
    ///
    /// Not an atomic claim: two concurrent calls may both announce a step, so listeners must be
    /// idempotent.
    ///
    /// # Errors
    ///
    /// When the API isn't registered, the store fails or a listener fails.
    pub async fn record(&self, key: Option<&str>) -> laravel::Result<()> {
        crate::onboarding().await?.record(self, key).await
    }

    /// Whether the store says the subject dismissed `key` (any step). `false` without a store.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn is_dismissed(&self, key: &str) -> laravel::Result<bool> {
        match &self.store {
            Some(store) => store.is_dismissed(self.subject.as_ref(), key).await,
            None => Ok(false),
        }
    }

    /// When the store says the subject completed `key`. `None` without a store.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn completed_at(&self, key: &str) -> laravel::Result<Option<Timestamp>> {
        match &self.store {
            Some(store) => store.completed_at(self.subject.as_ref(), key).await,
            None => Ok(None),
        }
    }
}

/// A target the redirect builder follows: an absolute URL or a path.
pub(crate) fn is_redirectable(target: &str) -> bool {
    target.starts_with("http://") || target.starts_with("https://") || target.starts_with('/')
}
