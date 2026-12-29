//! A YAML reader that refuses a key repeated in any mapping.
//!
//! `serde_yaml_ng` keeps the last of two equal keys without a word, so a
//! template could carry a value its author never sees. This reader builds the
//! JSON value itself and fails on the second occurrence, with the path and the
//! line of the key.

use std::cell::RefCell;
use std::fmt;

use plinth_application::{LineColumn, TemplateError};
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

/// Reads `yaml` into a JSON value; a key written twice in the same mapping is
/// an error, wherever the mapping is.
pub fn from_str(yaml: &str) -> Result<Value, TemplateError> {
    // The key written twice comes out beside the error of the library, which
    // only has words.
    let repeated = RefCell::new(None);
    let read = Strict(&repeated).deserialize(serde_yaml_ng::Deserializer::from_str(yaml));
    read.map_err(|error| {
        let detail = error.to_string();
        // The library knows a place it does not always say, as at the root.
        let at = error
            .location()
            .map(|place| (place.line(), place.column()))
            .filter(|at| detail.contains(&said_at(*at)));
        match repeated.take() {
            Some(key) => TemplateError::Repeated {
                path: path_of(&detail, &key, at),
                key,
                at,
            },
            None => TemplateError::Yaml { at, detail },
        }
    })
}

/// The path of the mapping that has `key` twice, which the library writes
/// before what this reader says, `said` being the whole.
fn path_of(said: &str, key: &str, at: Option<LineColumn>) -> String {
    let place = at.map(said_at).unwrap_or_default();
    said.strip_suffix(&format!("{}{place}", duplicate(key)))
        .and_then(|path| path.strip_suffix(": "))
        .unwrap_or_default()
        .to_string()
}

/// A place, as the library writes it.
fn said_at((line, column): LineColumn) -> String {
    format!(" at line {line} column {column}")
}

fn duplicate(key: &str) -> String {
    format!("duplicate key `{key}`")
}

/// Reads a JSON value under the no-duplicate-keys rule, and leaves in its
/// cell the key it finds twice.
#[derive(Clone, Copy)]
struct Strict<'a>(&'a RefCell<Option<String>>);

impl<'de> DeserializeSeed<'de> for Strict<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Strict<'_> {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a YAML value")
    }

    fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }

    fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
        Ok(v.into())
    }

    /// `.inf` and `.nan` have no JSON number: they become `null`, which the
    /// schema then refuses where a number is expected.
    fn visit_f64<E>(self, v: f64) -> Result<Value, E> {
        Ok(Number::from_f64(v).map_or(Value::Null, Value::Number))
    }

    fn visit_str<E>(self, v: &str) -> Result<Value, E> {
        Ok(Value::String(v.to_owned()))
    }

    fn visit_string<E>(self, v: String) -> Result<Value, E> {
        Ok(Value::String(v))
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_none<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element_seed(self)? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut entries = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            let value = map.next_value_seed(self)?;
            if entries.insert(key.clone(), value).is_some() {
                let error = de::Error::custom(duplicate(&key));
                self.0.replace(Some(key));
                return Err(error);
            }
        }
        Ok(Value::Object(entries))
    }
}
