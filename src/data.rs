//! What a flow looks like on the wire (PHP `StepData`, `FlowData`, `SectionData`).
//!
//! The JSON is the PHP twin's `toArray()` / `json_encode` output, key for key: a whole-number
//! percentage is written as `50`, not `50.0`, and empty `meta` as `[]`.

use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

use crate::events::{FlowCompleted, StepCompleted};

/// One step as data (PHP `StepData`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepData {
    /// The step's key.
    pub key: String,
    /// The title, translation keys resolved.
    pub title: Option<String>,
    /// The call to action, translation keys resolved.
    pub cta: Option<String>,
    /// The free-form action.
    pub action: Option<String>,
    /// Whether the step is complete for the subject.
    pub is_completed: bool,
    /// Whether the step is optional.
    pub is_optional: bool,
    /// Free-form data for the UI: a JSON list or object (`[]` when empty).
    #[serde(serialize_with = "php_array")]
    pub meta: Value,
    /// The section the step belongs to.
    pub group: Option<String>,
}

/// A flow as data (PHP `FlowData`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowData {
    /// The flow's title.
    pub title: Option<String>,
    /// Completion across the visible steps, optional ones included, `0.0`–`100.0`.
    #[serde(serialize_with = "php_float")]
    pub percentage: f64,
    /// The step to resume on (the same as `current_step`, as in PHP).
    pub next_step: Option<StepData>,
    /// The first incomplete visible step.
    pub current_step: Option<StepData>,
    /// Whether every required visible step is complete.
    pub is_completed: bool,
    /// The visible steps, in order.
    pub steps: Vec<StepData>,
}

/// A group of steps as data (PHP `SectionData`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SectionData {
    /// The group name (`general` for steps without one).
    pub key: String,
    /// The title: the group name.
    pub title: Option<String>,
    /// Completion across the section's steps.
    #[serde(serialize_with = "php_float")]
    pub percentage: f64,
    /// Whether every required step of the section is complete.
    pub is_completed: bool,
    /// The section's steps, in order.
    pub steps: Vec<StepData>,
}

/// What recording a flow announces (see [`CollectCompletions`](crate::actions::CollectCompletions)).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Completions {
    /// One event per newly complete step, in order.
    pub steps: Vec<StepCompleted>,
    /// The flow's event, when this record finishes it.
    pub flow: Option<FlowCompleted>,
}

/// `json_encode` writes a whole float without a fraction (`50`), so the wire does too.
// serde passes `&f64`.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn php_float<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    // A whole percentage is at most 100, so the cast is exact.
    #[allow(clippy::cast_possible_truncation)]
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 1e15 {
        serializer.serialize_i64(*value as i64)
    } else {
        serializer.serialize_f64(*value)
    }
}

/// PHP arrays: an empty map and `null` are both the empty array `[]`.
fn php_array<S: Serializer>(value: &Value, serializer: S) -> Result<S::Ok, S::Error> {
    match value {
        Value::Null => Vec::<Value>::new().serialize(serializer),
        Value::Object(map) if map.is_empty() => Vec::<Value>::new().serialize(serializer),
        other => other.serialize(serializer),
    }
}

/// PHP's `Collection::percentage`: `round(matching * 100 / total, 2)`, `None` for no items.
pub(crate) fn percentage(matching: usize, total: usize) -> Option<f64> {
    if total == 0 {
        return None;
    }
    // Step counts are tiny; f64 holds them exactly.
    #[allow(clippy::cast_precision_loss)]
    let raw = matching as f64 * 100.0 / total as f64;
    Some(round2(raw))
}

/// PHP's `round($value, 2)`: half away from zero.
fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn percentages_round_like_php() {
        assert_eq!(percentage(2, 3), Some(66.67));
        assert_eq!(percentage(1, 3), Some(33.33));
        assert_eq!(percentage(1, 8), Some(12.5));
        assert_eq!(percentage(0, 0), None);
    }

    #[test]
    fn whole_floats_and_empty_meta_serialize_like_php() -> serde_json::Result<()> {
        let step = StepData {
            key: "a".into(),
            title: None,
            cta: None,
            action: None,
            is_completed: true,
            is_optional: false,
            meta: json!({}),
            group: None,
        };
        let section = SectionData {
            key: "general".into(),
            title: Some("general".into()),
            percentage: 50.0,
            is_completed: true,
            steps: vec![step],
        };
        let json = serde_json::to_string(&section)?;
        assert!(json.contains("\"percentage\":50,"));
        assert!(json.contains("\"meta\":[]"));

        let thirds = FlowData {
            title: None,
            percentage: 66.67,
            next_step: None,
            current_step: None,
            is_completed: false,
            steps: Vec::new(),
        };
        assert!(serde_json::to_string(&thirds)?.contains("66.67"));
        Ok(())
    }
}
