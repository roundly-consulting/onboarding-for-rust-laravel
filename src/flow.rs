//! A flow definition (PHP `Flow`, before it is bound to a subject).

use crate::bound::BoundFlow;
use crate::step::Step;
use crate::subject::Subject;

/// The section key of steps without a group.
pub const UNGROUPED_SECTION: &str = "general";

/// An onboarding flow: a title and ordered steps. Read it for a subject with
/// [`bind`](Self::bind) (or through the API), which evaluates it into a [`BoundFlow`].
///
/// ```
/// use onboarding_for_rust_laravel::{Flow, Step};
///
/// let flow = Flow::titled("Profile setup")
///     .step(Step::new("Upload a photo").complete_when_filled("avatar_path"))
///     .step(Step::new("Add a bio").optional());
/// assert_eq!(flow.steps.len(), 2);
/// ```
#[derive(Debug, Clone, Default)]
pub struct Flow {
    /// The title.
    pub title: Option<String>,
    /// The steps as declared (the order they sort in is [`ordered`](Self::ordered)).
    pub steps: Vec<Step>,
}

impl Flow {
    /// An empty flow without a title.
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty flow with a title (PHP `Flow::make($title)`).
    pub fn titled(title: impl Into<String>) -> Self {
        Self {
            title: Some(title.into()),
            steps: Vec::new(),
        }
    }

    /// Sets the title.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Replaces the steps (PHP `of`).
    #[must_use]
    pub fn of(mut self, steps: impl IntoIterator<Item = Step>) -> Self {
        self.steps = steps.into_iter().collect();
        self
    }

    /// Appends a step (PHP `addStep`).
    #[must_use]
    pub fn step(mut self, step: Step) -> Self {
        self.steps.push(step);
        self
    }

    /// The steps in reading order: by `order` when any step has one (steps without one go
    /// last), else as declared. The sort is stable.
    pub fn ordered(&self) -> Vec<&Step> {
        let mut steps: Vec<&Step> = self.steps.iter().collect();
        if steps.iter().any(|step| step.order.is_some()) {
            steps.sort_by_key(|step| step.order.unwrap_or(i64::MAX));
        }
        steps
    }

    /// Evaluates the flow for `subject` through the registered API (so its store and a test's
    /// fake apply), or without a store outside an application.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn bind(&self, subject: Option<&Subject>) -> laravel::Result<BoundFlow> {
        if laravel::context::Context::current().is_some()
            && let Ok(api) = crate::onboarding().await
        {
            return api.bind(self, subject).await;
        }
        crate::actions::EvaluateFlow::new().execute(self, subject, None).await
    }
}

impl From<Vec<Step>> for Flow {
    fn from(steps: Vec<Step>) -> Self {
        Self::new().of(steps)
    }
}
