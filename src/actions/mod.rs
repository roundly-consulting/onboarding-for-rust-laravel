//! The package's use cases. The manager calls them; call them directly when you need one
//! without the container.

mod choose_flow;
mod collect_completions;
mod dismiss_step;
mod evaluate_flow;

pub(crate) use choose_flow::ChooseFlow;
pub use collect_completions::CollectCompletions;
pub use dismiss_step::DismissStep;
pub use evaluate_flow::EvaluateFlow;
