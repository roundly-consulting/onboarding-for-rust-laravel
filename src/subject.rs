//! The subject a flow is read for: a host model (PHP `Authenticatable|Model`).

use std::any::Any;
use std::fmt;
use std::sync::{Arc, OnceLock};

use laravel::model::Model;
use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey};
use serde::Serialize;
use serde_json::Value;

type Shared = Arc<dyn Any + Send + Sync>;

/// The subject of a flow: a host model (or any serializable value) with its `{type, id}`.
///
/// A flow's predicates receive it, typed (`complete_if(|user: Option<&User>| ..)`), and stores
/// key their records by its [`reference`](Self::reference). Cloning is cheap: the value is
/// shared.
///
/// ```ignore
/// let subject = Subject::of(&user);
/// let flow = onboarding().await?.for_subject(Some(&subject), None).await?;
/// ```
#[derive(Clone)]
pub struct Subject {
    reference: ModelRef,
    value: Shared,
    attributes: Arc<OnceLock<Value>>,
    serialize: fn(&(dyn Any + Send + Sync)) -> Value,
    extra: Arc<Vec<(String, Value)>>,
}

impl Subject {
    /// The subject for a host model: its morph name and key, and a copy of the model.
    pub fn of<M>(model: &M) -> Self
    where
        M: Model + Serialize + Send + Sync + 'static,
        M::Key: Into<RefKey>,
    {
        Self::new(ModelRef::of(model), model.clone())
    }

    /// A subject that isn't a model (PHP's non-Eloquent `Authenticatable`): any serializable
    /// value, identified by `reference`.
    pub fn new<T>(reference: ModelRef, value: T) -> Self
    where
        T: Serialize + Send + Sync + 'static,
    {
        Self {
            reference,
            value: Arc::new(value),
            attributes: Arc::new(OnceLock::new()),
            serialize: serialize_as::<T>,
            extra: Arc::new(Vec::new()),
        }
    }

    /// The subject with `value` at the dot `path` of its serialized form, over whatever the
    /// model serialized there. Use it for a column the model keeps out of its JSON
    /// (`#[serde(skip)]`, as a password or 2FA secret) that a flow's `complete_when_filled` /
    /// `exclude_when_filled` must see; PHP reads hidden attributes directly.
    #[must_use]
    pub fn with_attribute(mut self, path: impl Into<String>, value: Value) -> Self {
        let mut extra = Vec::clone(&self.extra);
        extra.push((path.into(), value));
        self.extra = Arc::new(extra);
        self.attributes = Arc::new(OnceLock::new());
        self
    }

    /// The subject's morph name and key.
    pub fn reference(&self) -> &ModelRef {
        &self.reference
    }

    /// The subject as `T`, when it is one.
    pub fn downcast<T: 'static>(&self) -> Option<&T> {
        self.value.downcast_ref::<T>()
    }

    /// Whether the subject is a `T`.
    pub fn is<T: 'static>(&self) -> bool {
        self.value.is::<T>()
    }

    /// The subject's serialized form (a model's columns and loaded relations, plus any
    /// [`with_attribute`](Self::with_attribute) values), computed once.
    pub fn attributes(&self) -> &Value {
        self.attributes.get_or_init(|| {
            let mut attributes = (self.serialize)(self.value.as_ref());
            for (path, value) in self.extra.iter() {
                set_path(&mut attributes, path, value.clone());
            }
            attributes
        })
    }

    /// A value from the subject's serialized form by dot path (`profile.avatar`, `teams.0`),
    /// as PHP's `data_get`.
    pub fn get(&self, path: &str) -> Option<&Value> {
        path.split('.')
            .try_fold(self.attributes(), |value, segment| match value {
                Value::Object(map) => map.get(segment),
                Value::Array(items) => segment.parse::<usize>().ok().and_then(|index| items.get(index)),
                _ => None,
            })
    }

    /// Whether `other` is the same subject (same morph name and key).
    pub fn is_same(&self, other: &Self) -> bool {
        self.reference == other.reference
    }
}

impl fmt::Debug for Subject {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("Subject").field(&self.reference).finish()
    }
}

/// Sets `value` at the dot `path`, turning anything in the way into an object.
fn set_path(target: &mut Value, path: &str, value: Value) {
    let mut current = target;
    for segment in path.split('.') {
        current = child(current, segment);
    }
    *current = value;
}

/// The child `segment` of `current` for `data_set`, created when missing. A list takes an
/// index in place, or one past its end to append; any other key turns it into a map keyed
/// by position, as a PHP array would become. A scalar or null becomes an empty map.
fn child<'a>(current: &'a mut Value, segment: &str) -> &'a mut Value {
    let slot = match &*current {
        Value::Array(items) => index(segment).filter(|index| *index <= items.len()),
        _ => None,
    };
    if let Value::Array(items) = &mut *current {
        if slot == Some(items.len()) {
            items.push(Value::Null);
        } else if slot.is_none() {
            let keyed = std::mem::take(items)
                .into_iter()
                .enumerate()
                .map(|(position, item)| (position.to_string(), item))
                .collect();
            *current = Value::Object(keyed);
        }
    }
    if slot.is_none() && !current.is_object() {
        *current = Value::Object(serde_json::Map::new());
    }
    match (current, slot) {
        (Value::Array(items), Some(index)) => &mut items[index],
        (Value::Object(map), _) => map.entry(segment).or_insert(Value::Null),
        (other, _) => other,
    }
}

/// A list index as PHP reads an integer array key: digits without a leading zero.
fn index(segment: &str) -> Option<usize> {
    let canonical = !segment.is_empty()
        && segment.bytes().all(|byte| byte.is_ascii_digit())
        && (segment == "0" || !segment.starts_with('0'));
    canonical.then(|| segment.parse().ok()).flatten()
}

fn serialize_as<T: Serialize + 'static>(value: &(dyn Any + Send + Sync)) -> Value {
    value
        .downcast_ref::<T>()
        .and_then(|value| serde_json::to_value(value).ok())
        .unwrap_or(Value::Null)
}

/// A typed view of an optional subject: `U` itself when the subject is a `U`, the [`Subject`]
/// when `U` is `Subject`, otherwise `None`.
pub(crate) fn view<U: 'static>(subject: Option<&Subject>) -> Option<&U> {
    let subject = subject?;
    (subject as &dyn Any)
        .downcast_ref::<U>()
        .or_else(|| subject.downcast::<U>())
}

/// PHP's `filled()`: not null, not a blank string, not an empty list or map.
pub(crate) fn filled(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.trim_matches(PHP_TRIM).is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
        Some(Value::Bool(_) | Value::Number(_)) => true,
    }
}

/// PHP's `(bool)` cast of a JSON value.
pub(crate) fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|number| number != 0.0),
        Some(Value::String(text)) => !(text.is_empty() || text == "0"),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
    }
}

/// PHP's "relation has a value": a model, a non-empty list, or any other non-null value.
pub(crate) fn has_value(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
        Some(_) => true,
    }
}

/// The characters PHP's `trim()` strips.
const PHP_TRIM: &[char] = &[' ', '\t', '\n', '\r', '\0', '\x0B'];

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn php_rules_read_json_values() {
        assert!(!filled(Some(&json!("  "))));
        assert!(filled(Some(&json!(0))));
        assert!(!filled(Some(&json!({}))));
        assert!(!truthy(Some(&json!("0"))));
        assert!(!truthy(Some(&json!(0.0))));
        assert!(truthy(Some(&json!("false"))));
        assert!(!truthy(Some(&json!([]))));
        assert!(has_value(Some(&json!(false))));
        assert!(!has_value(Some(&json!([]))));
        assert!(!has_value(None));
    }

    #[test]
    fn paths_walk_objects_and_lists() {
        let subject = Subject::new(
            ModelRef::new("user", 1),
            json!({"profile": {"avatar": "x"}, "teams": [{"id": 4}]}),
        );
        assert_eq!(subject.get("profile.avatar"), Some(&json!("x")));
        assert_eq!(subject.get("teams.0.id"), Some(&json!(4)));
        assert_eq!(subject.get("teams.x"), None);
        assert_eq!(subject.get("profile.avatar.deeper"), None);
        assert!(subject.is::<Value>());
        assert!(view::<Subject>(Some(&subject)).is_some());
        assert!(view::<String>(Some(&subject)).is_none());
        assert_eq!(
            format!("{subject:?}"),
            "Subject(ModelRef { kind: \"user\", id: Int(1) })"
        );
    }
}
