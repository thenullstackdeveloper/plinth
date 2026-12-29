//! A walk over the template schema, for the tests that watch it: which
//! properties the schema declares, and which of them a template uses. Pure
//! functions over `serde_json::Value`.

use std::collections::BTreeSet;

use serde_json::Value;

/// Keywords whose value maps names to subschemas.
const MAPS_OF_SUBSCHEMAS: [&str; 2] = ["properties", "$defs"];
/// Keywords whose value is one subschema.
const SINGLE_SUBSCHEMAS: [&str; 4] = ["items", "additionalProperties", "not", "propertyNames"];
/// Keywords whose value is a list of subschemas.
const LISTS_OF_SUBSCHEMAS: [&str; 3] = ["allOf", "anyOf", "oneOf"];
/// Keywords whose value is one subschema of the same instance.
const BRANCHES: [&str; 3] = ["if", "then", "else"];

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
    for keyword in SINGLE_SUBSCHEMAS.into_iter().chain(BRANCHES) {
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
/// reached through a `$ref` hangs from the `$ref`'s target, and one of the
/// value of a map's entry from its `additionalProperties`.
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
    for keyword in BRANCHES {
        if let Some(branch) = object.get(keyword) {
            let branch_at = format!("{at}/{keyword}");
            visit(root, branch, &branch_at, instance, instance_at, sites);
        }
    }
    match instance {
        Value::Object(entries) => {
            let properties = object.get("properties").and_then(Value::as_object);
            let additional = object.get("additionalProperties");
            for (key, value) in entries {
                let key_at = format!("{instance_at}/{}", escape(key));
                match properties.and_then(|properties| properties.get(key)) {
                    Some(property) => {
                        let property_at = format!("{at}/properties/{}", escape(key));
                        sites.insert((property_at.clone(), key_at.clone()));
                        visit(root, property, &property_at, value, &key_at, sites);
                    }
                    // A key the properties do not name is an entry of the
                    // map `additionalProperties` describes, not a property:
                    // only the properties of its value are sites.
                    None => {
                        if let Some(additional) = additional {
                            let additional_at = format!("{at}/additionalProperties");
                            visit(root, additional, &additional_at, value, &key_at, sites);
                        }
                    }
                }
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
            "a": { "type": "string" },
            "b": { "type": "array", "items": { "$ref": "#/$defs/d" } },
            "e": { "type": "array", "items": { "type": "string" } },
            "x/y~z": { "type": "string" }
          },
          "$defs": {
            "d": { "type": "object", "properties": { "c": { "type": "integer" } } }
          },
          "anyOf": [ { "enum": ["k"] }, { "const": "y" } ]
        })
    }

    fn strings<const N: usize>(items: [&str; N]) -> BTreeSet<String> {
        items.into_iter().map(String::from).collect()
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

    #[test]
    fn property_sites_follow_additional_properties() {
        let schema = json!({
          "type": "object",
          "properties": {
            "m": {
              "type": "object",
              "properties": { "fixed": { "type": "string" } },
              "additionalProperties": {
                "type": "object",
                "properties": { "v": { "type": "string" } }
              }
            }
          }
        });
        assert!(
            property_pointers(&schema).contains("/properties/m/additionalProperties/properties/v")
        );
        let instance = json!({"m": {"fixed": "f", "es": {"v": "x"}, "fr": {}}});
        let expected: BTreeSet<(String, String)> = [
            ("/properties/m", "/m"),
            ("/properties/m/properties/fixed", "/m/fixed"),
            ("/properties/m/additionalProperties/properties/v", "/m/es/v"),
        ]
        .into_iter()
        .map(|(schema, instance)| (schema.to_string(), instance.to_string()))
        .collect();
        assert_eq!(property_sites(&schema, &instance), expected);
    }
}
