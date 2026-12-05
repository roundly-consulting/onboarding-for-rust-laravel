//! The test double (PHP `OnboardingFake`).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use laravel::Application;
use package_toolkit_for_rust_laravel::async_trait;
use package_toolkit_for_rust_laravel::reference::ModelRef;

use crate::actions::{CollectCompletions, DismissStep};
use crate::bound::BoundFlow;
use crate::contract::{OnboardingApi, Resolver};
use crate::events::{FlowCompleted, StepCompleted};
use crate::flow::Flow;
use crate::manager::OnboardingManager;
use crate::store::{InMemoryOnboardingStore, OnboardingStore};
use crate::subject::Subject;

/// A dismissal the fake saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dismissal {
    /// The subject (`None` without one).
    pub subject: Option<ModelRef>,
    /// The step key.
    pub step: String,
}

/// Everything a fake recorded.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Recorded {
    /// The `StepCompleted` announcements.
    pub steps: Vec<StepCompleted>,
    /// The `FlowCompleted` announcements.
    pub flows: Vec<FlowCompleted>,
    /// The dismissals.
    pub dismissals: Vec<Dismissal>,
}

/// A recording API for host tests (PHP `Onboarding::fake()`).
///
/// It keeps the flows, resolver and default key of the API it replaces, uses a seedable
/// [`InMemoryOnboardingStore`] ([`seed_completed`](Self::seed_completed),
/// [`seed_dismissed`](Self::seed_dismissed)), records every dismissal (through a flow, the API or
/// a model's `dismiss_onboarding_step`) and captures the two events instead of dispatching them.
///
/// ```ignore
/// let fake = OnboardingFake::install(&app).await?;
/// user.onboarding(None).await?.unwrap().record(None).await?;
/// fake.assert_step_completed("photo");
/// ```
pub struct OnboardingFake {
    manager: OnboardingManager,
    memory: Arc<InMemoryOnboardingStore>,
    recorded: Mutex<Recorded>,
}

impl std::fmt::Debug for OnboardingFake {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OnboardingFake")
            .field("manager", &self.manager)
            .field("recorded", &*self.lock())
            .finish_non_exhaustive()
    }
}

impl Default for OnboardingFake {
    fn default() -> Self {
        Self::new()
    }
}

impl OnboardingFake {
    /// A fake with no flows.
    pub fn new() -> Self {
        Self::with_manager(OnboardingManager::new(), Recorded::default())
    }

    /// A fake that keeps `api`'s flows, resolver and default key (and, when `api` is a fake,
    /// what it recorded).
    pub fn adopting(api: &dyn OnboardingApi) -> Self {
        Self::with_manager(OnboardingManager::adopting(api), api.recorded().unwrap_or_default())
    }

    /// Swaps a fake that adopts the registered API into `app`, and returns it.
    ///
    /// # Errors
    ///
    /// When the provider isn't registered.
    pub async fn install(app: &Application) -> laravel::Result<Arc<Self>> {
        let current = crate::onboarding().await?;
        let fake = Arc::new(Self::adopting(&*current));
        app.swap_as(Arc::clone(&fake) as Arc<dyn OnboardingApi>);
        Ok(fake)
    }

    fn with_manager(manager: OnboardingManager, recorded: Recorded) -> Self {
        let memory = Arc::new(InMemoryOnboardingStore::new());
        manager.use_store(Arc::clone(&memory) as Arc<dyn OnboardingStore>);
        Self {
            manager,
            memory,
            recorded: Mutex::new(recorded),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Recorded> {
        self.recorded.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The in-memory store.
    pub fn memory(&self) -> &Arc<InMemoryOnboardingStore> {
        &self.memory
    }

    /// Seeds steps the subject already completed: `completed_at` reports them, and `record`
    /// doesn't announce them again.
    pub fn seed_completed(&self, subject: Option<&Subject>, steps: &[&str]) -> &Self {
        for step in steps {
            self.memory.mark_completed(subject, step, None);
        }
        self
    }

    /// Seeds steps the subject already dismissed.
    pub fn seed_dismissed(&self, subject: Option<&Subject>, steps: &[&str]) -> &Self {
        for step in steps {
            self.memory.dismiss(subject, step);
        }
        self
    }

    /// Everything recorded so far.
    pub fn recorded_so_far(&self) -> Recorded {
        self.lock().clone()
    }

    /// Asserts that `StepCompleted` was announced for `key`.
    ///
    /// # Panics
    ///
    /// When it wasn't.
    #[track_caller]
    pub fn assert_step_completed(&self, key: &str) -> &Self {
        self.assert_step_completed_where(key, |_| true)
    }

    /// Asserts that `StepCompleted` was announced for `key` and passes `check` (the subject,
    /// for example).
    ///
    /// # Panics
    ///
    /// When it wasn't.
    #[track_caller]
    pub fn assert_step_completed_where(&self, key: &str, check: impl Fn(&StepCompleted) -> bool) -> &Self {
        assert!(
            self.lock()
                .steps
                .iter()
                .any(|event| event.step.key == key && check(event)),
            "The expected [StepCompleted] event for onboarding step [{key}] was not dispatched."
        );
        self
    }

    /// Asserts that no `StepCompleted` was announced for `key`.
    ///
    /// # Panics
    ///
    /// When one was.
    #[track_caller]
    pub fn assert_step_not_completed(&self, key: &str) -> &Self {
        assert!(
            !self.lock().steps.iter().any(|event| event.step.key == key),
            "The unexpected [StepCompleted] event for onboarding step [{key}] was dispatched."
        );
        self
    }

    /// Asserts that `FlowCompleted` was announced, for a flow titled `title` when given
    /// (titles, not registry keys, travel on the event).
    ///
    /// # Panics
    ///
    /// When it wasn't.
    #[track_caller]
    pub fn assert_flow_completed(&self, title: Option<&str>) -> &Self {
        assert!(
            self.lock()
                .flows
                .iter()
                .any(|event| title.is_none_or(|title| event.flow.title.as_deref() == Some(title))),
            "The expected [FlowCompleted] event was not dispatched."
        );
        self
    }

    /// Asserts that nothing was announced.
    ///
    /// # Panics
    ///
    /// When something was.
    #[track_caller]
    pub fn assert_nothing_recorded(&self) -> &Self {
        let recorded = self.lock();
        assert!(
            recorded.steps.is_empty(),
            "The unexpected [StepCompleted] event was dispatched."
        );
        assert!(
            recorded.flows.is_empty(),
            "The unexpected [FlowCompleted] event was dispatched."
        );
        self
    }

    /// Asserts that `step` was dismissed, for `subject` when given, else for anyone.
    ///
    /// # Panics
    ///
    /// When it wasn't.
    #[track_caller]
    pub fn assert_dismissed(&self, step: &str, subject: Option<&Subject>) -> &Self {
        let for_subject = if subject.is_some() {
            " for the given subject"
        } else {
            ""
        };
        assert!(
            self.dismissals_of(step, subject) > 0,
            "Expected onboarding step [{step}] to be dismissed{for_subject}, but it was not."
        );
        self
    }

    /// Asserts that `step` wasn't dismissed, for `subject` when given, else by anyone.
    ///
    /// # Panics
    ///
    /// When it was.
    #[track_caller]
    pub fn assert_not_dismissed(&self, step: &str, subject: Option<&Subject>) -> &Self {
        let for_subject = if subject.is_some() {
            " for the given subject"
        } else {
            ""
        };
        assert!(
            self.dismissals_of(step, subject) == 0,
            "Expected onboarding step [{step}] not to be dismissed{for_subject}, but it was."
        );
        self
    }

    /// Asserts that no step was dismissed.
    ///
    /// # Panics
    ///
    /// When one was.
    #[track_caller]
    pub fn assert_nothing_dismissed(&self) -> &Self {
        assert!(
            self.lock().dismissals.is_empty(),
            "Expected no onboarding step to be dismissed, but some were."
        );
        self
    }

    fn dismissals_of(&self, step: &str, subject: Option<&Subject>) -> usize {
        self.lock()
            .dismissals
            .iter()
            .filter(|dismissal| {
                dismissal.step == step
                    && subject.is_none_or(|subject| dismissal.subject.as_ref() == Some(subject.reference()))
            })
            .count()
    }
}

#[async_trait]
impl OnboardingApi for OnboardingFake {
    fn register(&self, key: &str, flow: Flow) {
        self.manager.register(key, flow);
    }

    fn register_default(&self, flow: Flow) {
        self.manager.register_default(flow);
    }

    fn default_key(&self) -> String {
        self.manager.default_key()
    }

    fn set_default_key(&self, key: &str) {
        self.manager.set_default_key(key);
    }

    fn find(&self, key: &str) -> Option<Flow> {
        self.manager.find(key)
    }

    fn has(&self, key: &str) -> bool {
        self.manager.has(key)
    }

    fn forget(&self, key: &str) {
        self.manager.forget(key);
    }

    fn flush(&self) {
        self.manager.flush();
    }

    fn all(&self) -> Vec<(String, Flow)> {
        self.manager.all()
    }

    fn resolve_using(&self, resolver: Resolver) {
        self.manager.resolve_using(resolver);
    }

    fn resolver(&self) -> Option<Resolver> {
        self.manager.resolver()
    }

    /// The fake never uses a real store; the call is accepted and ignored, so host code that
    /// configures one keeps working.
    fn use_store(&self, _store: Arc<dyn OnboardingStore>) {}

    async fn store(&self) -> laravel::Result<Option<Arc<dyn OnboardingStore>>> {
        Ok(Some(Arc::clone(&self.memory) as Arc<dyn OnboardingStore>))
    }

    async fn bind(&self, flow: &Flow, subject: Option<&Subject>) -> laravel::Result<BoundFlow> {
        self.manager.bind(flow, subject).await
    }

    async fn for_subject(&self, subject: Option<&Subject>, key: Option<&str>) -> laravel::Result<Option<BoundFlow>> {
        self.manager.for_subject(subject, key).await
    }

    async fn resolve_for(
        &self,
        subject: Option<&Subject>,
        fallback: Option<&str>,
    ) -> laravel::Result<Option<BoundFlow>> {
        self.manager.resolve_for(subject, fallback).await
    }

    async fn dismiss_step(&self, flow: &BoundFlow, step: &str) -> laravel::Result<()> {
        let store = Arc::clone(&self.memory) as Arc<dyn OnboardingStore>;
        if let Some(step) = DismissStep::new().execute(flow, step, Some(&store)).await? {
            self.lock().dismissals.push(Dismissal {
                subject: flow.subject().map(|subject| subject.reference().clone()),
                step,
            });
        }
        Ok(())
    }

    async fn record(&self, flow: &BoundFlow, key: Option<&str>) -> laravel::Result<()> {
        let store = Arc::clone(&self.memory) as Arc<dyn OnboardingStore>;
        let completions = CollectCompletions::new().execute(flow, key, Some(&store)).await?;
        let mut recorded = self.lock();
        recorded.steps.extend(completions.steps);
        recorded.flows.extend(completions.flow);
        Ok(())
    }

    fn recorded(&self) -> Option<Recorded> {
        Some(self.recorded_so_far())
    }
}
