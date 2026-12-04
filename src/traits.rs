//! The host-model trait (PHP `GetsOnboarded`).

use laravel::model::Model;
use package_toolkit_for_rust_laravel::reference::RefKey;
use serde::Serialize;

use crate::bound::{BoundFlow, BoundStep};
use crate::flow::Flow;
use crate::onboarding;
use crate::subject::Subject;

/// Onboarding reads and writes for a host model. Every method goes through
/// [`onboarding()`](crate::onboarding), so a test's fake sees them.
///
/// ```ignore
/// impl GetsOnboarded for User {}
///
/// if !user.has_completed_onboarding(None).await? {
///     let next = user.next_onboarding_step(None).await?;
/// }
/// ```
pub trait GetsOnboarded: Model + Serialize + Send + Sync + 'static
where
    Self::Key: Into<RefKey>,
{
    /// This model as a flow subject.
    fn onboarding_subject(&self) -> Subject {
        Subject::of(self)
    }

    /// The flow key this model falls back to when the resolver has no answer (`None`: the
    /// default flow). Override it per model.
    fn default_onboarding_key(&self) -> Option<String> {
        None
    }

    /// This model's flow: `key`'s; without a key, the resolver's choice, else
    /// [`default_onboarding_key`](Self::default_onboarding_key)'s. `None` when there is none.
    fn onboarding(&self, key: Option<&str>) -> impl Future<Output = laravel::Result<Option<BoundFlow>>> + Send {
        async move {
            let subject = self.onboarding_subject();
            let api = onboarding().await?;
            match key {
                Some(key) => api.for_subject(Some(&subject), Some(key)).await,
                None => {
                    api.resolve_for(Some(&subject), self.default_onboarding_key().as_deref())
                        .await
                }
            }
        }
    }

    /// [`onboarding`](Self::onboarding), falling back to `default` read for this model.
    fn onboarding_or(
        &self,
        key: Option<&str>,
        default: &Flow,
    ) -> impl Future<Output = laravel::Result<BoundFlow>> + Send {
        async move {
            match self.onboarding(key).await? {
                Some(flow) => Ok(flow),
                None => {
                    onboarding()
                        .await?
                        .bind(default, Some(&self.onboarding_subject()))
                        .await
                }
            }
        }
    }

    /// The API's choice for this model, exactly as `for_subject(model, None)`: the resolver's
    /// flow, else the default flow (ignores `default_onboarding_key`).
    fn resolved_onboarding(&self) -> impl Future<Output = laravel::Result<Option<BoundFlow>>> + Send {
        async move {
            onboarding()
                .await?
                .for_subject(Some(&self.onboarding_subject()), None)
                .await
        }
    }

    /// Whether the flow is complete (`false` without a flow).
    fn has_completed_onboarding(&self, key: Option<&str>) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move { Ok(self.onboarding(key).await?.is_some_and(|flow| flow.is_completed())) }
    }

    /// Whether the flow is in progress (`false` without a flow).
    fn is_onboarding(&self, key: Option<&str>) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move { Ok(self.onboarding(key).await?.is_some_and(|flow| flow.is_in_progress())) }
    }

    /// The flow's completion percentage (`0.0` without a flow).
    fn onboarding_progress(&self, key: Option<&str>) -> impl Future<Output = laravel::Result<f64>> + Send {
        async move {
            Ok(self
                .onboarding(key)
                .await?
                .map_or(0.0, |flow| flow.percentage_completed()))
        }
    }

    /// The step to resume on.
    fn next_onboarding_step(
        &self,
        key: Option<&str>,
    ) -> impl Future<Output = laravel::Result<Option<BoundStep>>> + Send {
        async move {
            Ok(self
                .onboarding(key)
                .await?
                .and_then(|flow| flow.current_step().cloned()))
        }
    }

    /// Dismisses an optional, dismissible step of this model's flow. A no-op without a store,
    /// for an unknown flow or step, and for a required or non-dismissible step.
    fn dismiss_onboarding_step(
        &self,
        step: &str,
        key: Option<&str>,
    ) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            if let Some(mut flow) = self.onboarding(key).await? {
                flow.dismiss(step).await?;
            }
            Ok(())
        }
    }
}
