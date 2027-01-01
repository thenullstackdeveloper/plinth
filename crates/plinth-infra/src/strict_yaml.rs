//! A YAML reader that refuses a key repeated in any mapping.
//!
//! `serde_yaml_ng` keeps the last of two equal keys without a word, so a
//! template could carry a value its author never sees. This reader builds the
//! JSON value itself and fails on the second occurrence, with the path and the
//! line of the key.

use std::cell::{Cell, RefCell};
use std::fmt;

use plinth_application::{LineColumn, TemplateError};
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

/// Reads `yaml` into a JSON value; a key written twice in the same mapping is
/// an error, wherever the mapping is.
pub fn from_str(yaml: &str) -> Result<Value, TemplateError> {
    from_str_within(yaml, usize::MAX)
}

/// [`from_str`] for a `yaml` that says at most `most`: a byte for each value, and
/// those of its texts and its keys. What it repeats with `*` counts each time, before
/// it is copied, so a small file cannot unfold into all the memory.
pub fn from_str_within(yaml: &str, most: usize) -> Result<Value, TemplateError> {
    // The key written twice comes out beside the error of the library, which
    // only has words.
    let repeated = RefCell::new(None);
    let left = Cell::new(most);
    let strict = Strict {
        repeated: &repeated,
        left: &left,
    };
    let read = strict.deserialize(serde_yaml_ng::Deserializer::from_str(yaml));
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

/// Reads a JSON value under the no-duplicate-keys rule.
#[derive(Clone, Copy)]
struct Strict<'a> {
    /// Where it leaves the key it finds twice.
    repeated: &'a RefCell<Option<String>>,
    /// How much more the file can say.
    left: &'a Cell<usize>,
}

impl Strict<'_> {
    /// Takes `bytes` of what the file can still say.
    fn takes<E: de::Error>(self, bytes: usize) -> Result<(), E> {
        let left = self.left.get().checked_sub(bytes);
        self.left
            .set(left.ok_or_else(|| E::custom("it says too much"))?);
        Ok(())
    }
}

impl<'de> DeserializeSeed<'de> for Strict<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        self.takes(1)?;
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

    /// One no smaller type has: a number all the same, and too large for anything.
    fn visit_u128<E: de::Error>(self, v: u128) -> Result<Value, E> {
        self.visit_f64(v as f64)
    }

    fn visit_i128<E: de::Error>(self, v: i128) -> Result<Value, E> {
        self.visit_f64(v as f64)
    }

    /// `.inf` and `.nan` have no JSON number: they become `null`, which the
    /// schema then refuses where a number is expected.
    fn visit_f64<E>(self, v: f64) -> Result<Value, E> {
        Ok(Number::from_f64(v).map_or(Value::Null, Value::Number))
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Value, E> {
        self.takes(v.len())?;
        Ok(Value::String(v.to_owned()))
    }

    fn visit_string<E: de::Error>(self, v: String) -> Result<Value, E> {
        self.takes(v.len())?;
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
            self.takes(key.len())?;
            let value = map.next_value_seed(self)?;
            if entries.insert(key.clone(), value).is_some() {
                let error = de::Error::custom(duplicate(&key));
                self.repeated.replace(Some(key));
                return Err(error);
            }
        }
        Ok(Value::Object(entries))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A byte for each value, and those of each text and each key.
    #[test]
    fn a_yaml_says_as_much_as_it_can_and_no_more() {
        // The map, `a`, its list, and two texts of three letters.
        let yaml = "a: [xyz, xyz]";
        let whole = 1 + 1 + 1 + 2 * (1 + 3);
        assert_eq!(
            from_str_within(yaml, whole),
            Ok(json!({ "a": ["xyz", "xyz"] }))
        );
        assert!(from_str_within(yaml, whole - 1).is_err());
        // What is repeated counts as if it were written again.
        let again = "a: [&x xyz, *x]";
        assert!(from_str_within(again, whole).is_ok());
        assert!(from_str_within(again, whole - 1).is_err());
        assert!(from_str(again).is_ok());
    }

    #[test]
    fn a_number_larger_than_any_is_a_number() {
        let read = from_str("[99999999999999999999999, -99999999999999999999999]");
        assert_eq!(read, Ok(json!([1e23, -1e23])));
    }
}
