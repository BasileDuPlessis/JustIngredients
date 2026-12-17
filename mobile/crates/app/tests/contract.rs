//! The DTOs of `app::api` read what `contracts/openapi.yaml` says the server sends (ADR 2).
//!
//! The contract is the server's own (its CI fails if the file is not what it makes). For each
//! response, two bodies are made from its schema: one with every property, one with the
//! required ones only. Both must read: the first catches a type or a name the app reads wrongly,
//! the second a field the app requires but the server may leave out. Every value of an enum
//! the app reads as text must be known to it.

use std::path::Path;

use app::api::{Problem, Profile, RecipeList, RecipeView};
use serde_json::{Map, Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Contract {
    schemas: Value,
}

impl Contract {
    fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../contracts/openapi.yaml");
        let document: Value = yaml_serde::from_str(&std::fs::read_to_string(path)?)?;
        let schemas = document
            .pointer("/components/schemas")
            .cloned()
            .ok_or("no components.schemas")?;
        Ok(Self { schemas })
    }

    fn schema(&self, name: &str) -> Result<&Value, String> {
        self.schemas
            .get(name)
            .ok_or_else(|| format!("no schema {name}"))
    }

    /// A body for `schema`, with every property (`full`) or only the required ones.
    fn instance(&self, schema: &Value, full: bool) -> Result<Value, String> {
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            let name = reference
                .strip_prefix("#/components/schemas/")
                .ok_or_else(|| format!("unknown $ref {reference}"))?;
            return self.instance(self.schema(name)?, full);
        }
        if let Some(choices) = schema.get("oneOf").and_then(Value::as_array) {
            // The first choice that is not `null`
            let choice = choices
                .iter()
                .find(|choice| choice.get("type") != Some(&json!("null")))
                .ok_or("oneOf of nulls only")?;
            return self.instance(choice, full);
        }
        if let Some(values) = schema.get("enum").and_then(Value::as_array) {
            return values.first().cloned().ok_or_else(|| "empty enum".into());
        }
        let kind = match schema.get("type") {
            Some(Value::String(kind)) => kind.as_str(),
            // ["string", "null"]: the value, not the null
            Some(Value::Array(kinds)) => kinds
                .iter()
                .filter_map(Value::as_str)
                .find(|kind| *kind != "null")
                .ok_or("only null")?,
            _ if schema.get("properties").is_some() => "object",
            _ => return Err(format!("no type in {schema}")),
        };
        Ok(match kind {
            "string" if schema.get("format") == Some(&json!("date-time")) => {
                json!("2026-12-17T08:00:00Z")
            }
            "string" => json!("texte"),
            "integer" => json!(42),
            "number" => json!(1.5),
            "boolean" => json!(true),
            "array" => {
                let items = schema.get("items").ok_or("array without items")?;
                json!([self.instance(items, full)?])
            }
            "object" => {
                let required: Vec<&str> = schema
                    .get("required")
                    .and_then(Value::as_array)
                    .map(|names| names.iter().filter_map(Value::as_str).collect())
                    .unwrap_or_default();
                let mut object = Map::new();
                if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
                    for (name, property) in properties {
                        if full || required.contains(&name.as_str()) {
                            object.insert(name.clone(), self.instance(property, full)?);
                        }
                    }
                }
                Value::Object(object)
            }
            other => return Err(format!("type {other} not handled")),
        })
    }

    /// Both bodies of `name` read as `T`.
    fn reads<T: serde::de::DeserializeOwned>(&self, name: &str) -> Result<(), String> {
        for full in [true, false] {
            let body = self.instance(self.schema(name)?, full)?;
            serde_json::from_value::<T>(body.clone()).map_err(|error| {
                format!(
                    "{name} ({}): {error} in {body}",
                    if full { "full" } else { "required only" }
                )
            })?;
        }
        Ok(())
    }

    fn enum_values(&self, pointer: &str) -> Result<Vec<String>, String> {
        self.schemas
            .pointer(pointer)
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .ok_or_else(|| format!("no enum at {pointer}"))
    }
}

#[test]
fn every_response_the_app_reads_is_readable() -> TestResult {
    let contract = Contract::load()?;
    contract.reads::<Profile>("Profile")?;
    contract.reads::<RecipeList>("RecipeList")?;
    contract.reads::<RecipeView>("RecipeView")?;
    contract.reads::<Problem>("Problem")?;
    Ok(())
}

#[test]
fn the_app_knows_every_language_and_unit_view() -> TestResult {
    let contract = Contract::load()?;
    for lang in contract.enum_values("/Lang/enum")? {
        assert!(app::Lang::parse(&lang).is_some(), "language {lang}");
    }
    for view in contract.enum_values("/Profile/properties/unit_view/enum")? {
        assert!(app::Units::parse(&view).is_some(), "unit view {view}");
    }
    Ok(())
}

#[test]
fn the_recipe_says_what_the_phone_needs_to_show_it_offline() -> TestResult {
    let contract = Contract::load()?;
    let recipe = contract.schema("RecipeView")?;
    let required = recipe
        .get("required")
        .and_then(Value::as_array)
        .ok_or("RecipeView.required")?;
    for field in ["id", "ingredients", "linked", "english_recipe"] {
        assert!(required.contains(&json!(field)), "{field} required");
    }
    let stored = contract.schema("StoredMeasure")?;
    for field in ["quantity", "unit"] {
        assert!(
            stored.pointer(&format!("/properties/{field}")).is_some(),
            "{field}"
        );
    }
    Ok(())
}
