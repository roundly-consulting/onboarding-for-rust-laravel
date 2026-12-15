//! Persistence (PHP `OnboardingStore` + `InMemoryOnboardingStore`).

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use laravel::time::Timestamp;
use package_toolkit_for_rust_laravel::async_trait;
use package_toolkit_for_rust_laravel::reference::ModelRef;

use crate::subject::Subject;

/// Where a host keeps onboarding state. The package ships no table and is stateless without a
/// store: register one with [`use_store`](crate::OnboardingApi::use_store), or bind
/// `Arc<dyn OnboardingStore>` in the container.
///
/// The host owns the storage: persist completions (for example in a listener of
/// [`StepCompleted`](crate::StepCompleted)) and dismissals ([`mark_dismissed`](Self::mark_dismissed),
/// called when a subject dismisses an optional step), and answer the two reads. Key records by
/// the subject's [`reference`](Subject::reference) (`None` is the "no subject" bucket).
#[async_trait]
pub trait OnboardingStore: Send + Sync {
    /// Has the subject dismissed this (optional) step?
    async fn is_dismissed(&self, subject: Option<&Subject>, step_key: &str) -> laravel::Result<bool>;

    /// When (if ever) did the subject complete this step? `None` = unknown or never.
    async fn completed_at(&self, subject: Option<&Subject>, step_key: &str) -> laravel::Result<Option<Timestamp>>;

    /// Records that the subject dismissed this (optional, dismissible) step.
    async fn mark_dismissed(&self, subject: Option<&Subject>, step_key: &str) -> laravel::Result<()>;
}

#[derive(Debug, Default, Clone)]
struct State {
    dismissed: HashSet<String>,
    completed: HashMap<String, Timestamp>,
}

/// The store behind [`OnboardingFake`](crate::OnboardingFake): completions and dismissals in
/// memory, per subject reference (`None` is its own bucket).
#[derive(Debug, Default)]
pub struct InMemoryOnboardingStore {
    subjects: Mutex<HashMap<Option<ModelRef>, State>>,
}

impl InMemoryOnboardingStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records that the subject completed `step_key` at `at` (now when `None`).
    pub fn mark_completed(&self, subject: Option<&Subject>, step_key: &str, at: Option<Timestamp>) {
        self.lock()
            .entry(identify(subject))
            .or_default()
            .completed
            .insert(step_key.to_owned(), at.unwrap_or_else(now));
    }

    /// Records a dismissal (the sync form of [`OnboardingStore::mark_dismissed`]).
    pub fn dismiss(&self, subject: Option<&Subject>, step_key: &str) {
        self.lock()
            .entry(identify(subject))
            .or_default()
            .dismissed
            .insert(step_key.to_owned());
    }

    /// Whether the subject dismissed `step_key`.
    pub fn has_dismissed(&self, subject: Option<&Subject>, step_key: &str) -> bool {
        self.lock()
            .get(&identify(subject))
            .is_some_and(|state| state.dismissed.contains(step_key))
    }

    /// When the subject completed `step_key`.
    pub fn completion(&self, subject: Option<&Subject>, step_key: &str) -> Option<Timestamp> {
        self.lock()
            .get(&identify(subject))
            .and_then(|state| state.completed.get(step_key).copied())
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Option<ModelRef>, State>> {
        self.subjects.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn identify(subject: Option<&Subject>) -> Option<ModelRef> {
    subject.map(|subject| subject.reference().clone())
}

#[async_trait]
impl OnboardingStore for InMemoryOnboardingStore {
    async fn is_dismissed(&self, subject: Option<&Subject>, step_key: &str) -> laravel::Result<bool> {
        Ok(self.has_dismissed(subject, step_key))
    }

    async fn completed_at(&self, subject: Option<&Subject>, step_key: &str) -> laravel::Result<Option<Timestamp>> {
        Ok(self.completion(subject, step_key))
    }

    async fn mark_dismissed(&self, subject: Option<&Subject>, step_key: &str) -> laravel::Result<()> {
        self.dismiss(subject, step_key);
        Ok(())
    }
}

/// The application clock's time, or the system's outside an application (a fake seeded in a
/// plain test).
fn now() -> Timestamp {
    if laravel::context::Context::current().is_some() {
        laravel::now().timestamp()
    } else {
        Timestamp::now()
    }
}
