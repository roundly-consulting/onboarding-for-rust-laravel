//! The package's events (PHP `StepCompleted`, `FlowCompleted`), dispatched only by
//! [`BoundFlow::record`](crate::BoundFlow::record).
//!
//! They carry owned data rather than the live flow, so they serialize and listeners may be
//! queued. Listeners must be idempotent: two concurrent `record` calls may both announce the
//! same completion.

use laravel::event::Event;
use package_toolkit_for_rust_laravel::reference::ModelRef;
use serde::{Deserialize, Serialize};

use crate::data::{FlowData, StepData};

/// A step became complete for a subject.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Event)]
pub struct StepCompleted {
    /// The step.
    pub step: StepData,
    /// The subject (`None` when the flow was read without one).
    pub subject: Option<ModelRef>,
}

/// A flow became complete for a subject.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Event)]
pub struct FlowCompleted {
    /// The flow.
    pub flow: FlowData,
    /// The subject (`None` when the flow was read without one).
    pub subject: Option<ModelRef>,
}
