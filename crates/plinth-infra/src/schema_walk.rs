//! A walk over the template schema, for the tests that watch it: where each
//! `x-plinth-since` annotation is, which properties the schema declares, and
//! which of them a template uses. Pure functions over `serde_json::Value`.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// The annotation that says which minor of format 1 brought a property.
pub(crate) const SINCE: &str = "x-plinth-since";

/// Keywords whose value maps names to subschemas.
const MAPS_OF_SUBSCHEMAS: [&str; 2] = ["properties", "$defs"];
/// Keywords whose value is one subschema.
const SINGLE_SUBSCHEMAS: [&str; 4] = ["items", "additionalProperties", "not", "propertyNames"];
/// Keywords whose value is a list of subschemas.
const LISTS_OF_SUBSCHEMAS: [&str; 3] = ["allOf", "anyOf", "oneOf"];

/// A token of a JSON pointer (RFC 6901): `~` is `~0` and `/` is `~1`.
fn escape(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

/// Every subschema with its JSON pointer, the root first.
fn subschemas(schema: &Value) -> Vec<(String, &Value)> {
    let mut found = Vec::new();
    collect(schema, String::new(), &mut found);
    found
}

fn collect<'a>(node: &'a Value, pointer: String, found: &mut Vec<(String, &'a Value)>) {
    let Some(object) = node.as_object() else {
        return;
    };
    found.push((pointer.clone(), node));
    for keyword in MAPS_OF_SUBSCHEMAS {
        if let Some(entries) = object.get(keyword).and_then(Value::as_object) {
            for (name, sub) in entries {
                collect(sub, format!("{pointer}/{keyword}/{}", escape(name)), found);
            }
        }
    }
    for keyword in SINGLE_SUBSCHEMAS {
        if let Some(sub) = object.get(keyword) {
            collect(sub, format!("{pointer}/{keyword}"), found);
        }
    }
    for keyword in LISTS_OF_SUBSCHEMAS {
        if let Some(branches) = object.get(keyword).and_then(Value::as_array) {
            for (index, sub) in branches.iter().enumerate() {
                collect(sub, format!("{pointer}/{keyword}/{index}"), found);
            }
        }
    }
}

/// The minor of a well-formed annotation: `"1.N"`, with `N` from 1 to 9999
/// and no leading zeros.
fn since_minor(value: &Value) -> Option<u16> {
    let raw = value.as_str()?;
    let minor = raw.strip_prefix("1.")?.parse::<u16>().ok()?;
    ((1..=9999).contains(&minor) && format!("1.{minor}") == raw).then_some(minor)
}

/// The pointer of every subschema that carries `x-plinth-since`, with its
/// minor. Only the syntax is checked here, not the minor this Plinth reads
/// nor where the annotation is.
pub(crate) fn since_annotations(schema: &Value) -> Result<BTreeMap<String, u16>, String> {
    let mut annotations = BTreeMap::new();
    let mut malformed = Vec::new();
    for (pointer, sub) in subschemas(schema) {
        let Some(value) = sub.get(SINCE) else {
            continue;
        };
        match since_minor(value) {
            Some(minor) => {
                annotations.insert(pointer, minor);
            }
            None => malformed.push(format!("`{pointer}` has a malformed {SINCE}: {value}")),
        }
    }
    if malformed.is_empty() {
        Ok(annotations)
    } else {
        Err(malformed.join("; "))
    }
}

/// The pointer of every property of every subschema.
pub(crate) fn property_pointers(schema: &Value) -> BTreeSet<String> {
    subschemas(schema)
        .into_iter()
        .filter_map(|(pointer, sub)| {
            let names = sub.get("properties").and_then(Value::as_object)?;
            Some(
                names
                    .keys()
                    .map(move |name| format!("{pointer}/properties/{}", escape(name))),
            )
        })
        .flatten()
        .collect()
}

/// Where `instance` uses a property of `schema`: one pair of the property's
/// pointer in the schema and the key's pointer in the instance. A property
/// reached through a `$ref` hangs from the `$ref`'s target.
pub(crate) fn property_sites(schema: &Value, instance: &Value) -> BTreeSet<(String, String)> {
    let mut sites = BTreeSet::new();
    visit(schema, schema, "", instance, "", &mut sites);
    sites
}

fn visit(
    root: &Value,
    node: &Value,
    at: &str,
    instance: &Value,
    instance_at: &str,
    sites: &mut BTreeSet<(String, String)>,
) {
    let Some(object) = node.as_object() else {
        return;
    };
    if let Some(reference) = object.get("$ref").and_then(Value::as_str) {
        let target = reference
            .strip_prefix('#')
            .unwrap_or_else(|| panic!("the schema only has local $ref"));
        let resolved = root
            .pointer(target)
            .unwrap_or_else(|| panic!("the schema only has local $ref"));
        visit(root, resolved, target, instance, instance_at, sites);
    }
    for keyword in LISTS_OF_SUBSCHEMAS {
        if let Some(branches) = object.get(keyword).and_then(Value::as_array) {
            for (index, branch) in branches.iter().enumerate() {
                let branch_at = format!("{at}/{keyword}/{index}");
                visit(root, branch, &branch_at, instance, instance_at, sites);
            }
        }
    }
    match instance {
        Value::Object(entries) => {
            let Some(properties) = object.get("properties").and_then(Value::as_object) else {
                return;
            };
            for (key, value) in entries {
                let Some(property) = properties.get(key) else {
                    continue;
                };
                let property_at = format!("{at}/properties/{}", escape(key));
                let key_at = format!("{instance_at}/{}", escape(key));
                sites.insert((property_at.clone(), key_at.clone()));
                visit(root, property, &property_at, value, &key_at, sites);
            }
        }
        Value::Array(elements) => {
            let Some(items) = object.get("items") else {
                return;
            };
            let items_at = format!("{at}/items");
            for (index, element) in elements.iter().enumerate() {
                let element_at = format!("{instance_at}/{index}");
                visit(root, items, &items_at, element, &element_at, sites);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({
          "type": "object",
          "properties": {
            "a": { "type": "string", "x-plinth-since": "1.1" },
            "b": { "type": "array", "items": { "$ref": "#/$defs/d" } },
            "e": { "type": "array", "items": { "type": "string", "x-plinth-since": "1.3" } },
            "x/y~z": { "type": "string" }
          },
          "$defs": {
            "d": { "type": "object", "properties": { "c": { "type": "integer", "x-plinth-since": "1.2" } } }
          },
          "anyOf": [ { "enum": ["k"] }, { "const": "y", "x-plinth-since": "1.12" } ]
        })
    }

    fn strings<const N: usize>(items: [&str; N]) -> BTreeSet<String> {
        items.into_iter().map(String::from).collect()
    }

    #[test]
    fn since_annotations_are_found_in_every_kind_of_subschema() {
        let expected: BTreeMap<String, u16> = [
            ("/properties/a", 1),
            ("/properties/e/items", 3),
            ("/$defs/d/properties/c", 2),
            ("/anyOf/1", 12),
        ]
        .into_iter()
        .map(|(pointer, minor)| (pointer.to_string(), minor))
        .collect();
        assert_eq!(since_annotations(&sample()), Ok(expected));
    }

    #[test]
    fn a_malformed_since_annotation_is_reported() {
        for value in [
            json!("1.0"),
            json!("1"),
            json!("2.1"),
            json!("1.01"),
            json!("1.10000"),
            json!(" 1.1"),
            json!(1),
        ] {
            let mut schema = sample();
            *schema.pointer_mut("/properties/a/x-plinth-since").unwrap() = value.clone();
            assert_eq!(
                since_annotations(&schema),
                Err(format!(
                    "`/properties/a` has a malformed x-plinth-since: {}",
                    value
                )),
                "{value}"
            );
        }
    }

    #[test]
    fn property_pointers_lists_every_property_schema() {
        assert_eq!(
            property_pointers(&sample()),
            strings([
                "/properties/a",
                "/properties/b",
                "/properties/e",
                "/properties/x~1y~0z",
                "/$defs/d/properties/c",
            ])
        );
    }

    #[test]
    fn property_sites_follow_refs_and_items() {
        let instance = json!({"a": "t", "b": [{"c": 1}, {}], "z": 0});
        let expected: BTreeSet<(String, String)> = [
            ("/properties/a", "/a"),
            ("/properties/b", "/b"),
            ("/$defs/d/properties/c", "/b/0/c"),
        ]
        .into_iter()
        .map(|(schema, instance)| (schema.to_string(), instance.to_string()))
        .collect();
        assert_eq!(property_sites(&sample(), &instance), expected);
    }
}
