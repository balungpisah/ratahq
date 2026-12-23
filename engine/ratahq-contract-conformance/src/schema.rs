//! A closed JSON Schema (2020-12) evaluator for exactly the keywords the public contract uses.
//!
//! Loading refuses any keyword, pattern or reference outside that set, so a schema this evaluator
//! cannot fully apply never looks satisfied, not even inside `not` or `if`. `tests/fixtures.rs` holds it to the published fixture corpus, which
//! `scripts/check_public_contract.py` checks with the reference Python implementation.

use std::{
    cmp::Ordering,
    collections::BTreeMap,
    sync::{Mutex, PoisonError},
};

use regex::Regex;
use serde_json::{Map, Number, Value};

const TYPES: [&str; 7] = [
    "null", "boolean", "string", "array", "object", "number", "integer",
];

/// Every published schema document, by file name and by `$id`.
#[derive(Debug)]
pub(crate) struct Schemas {
    documents: BTreeMap<String, Value>,
    file_by_id: BTreeMap<String, String>,
    patterns: Mutex<BTreeMap<String, Regex>>,
}

impl Schemas {
    pub(crate) fn new(documents: BTreeMap<String, Value>) -> Result<Self, String> {
        let file_by_id = documents
            .iter()
            .filter_map(|(file, document)| {
                Some((document.get("$id")?.as_str()?.to_owned(), file.clone()))
            })
            .collect();
        let schemas = Self {
            documents,
            file_by_id,
            patterns: Mutex::new(BTreeMap::new()),
        };
        for (file, document) in &schemas.documents {
            schemas
                .supported(file, document)
                .map_err(|error| format!("{file}: {error}"))?;
        }
        Ok(schemas)
    }

    /// Refuse a schema that uses anything `keyword` does not implement.
    fn supported(&self, file: &str, schema: &Value) -> Result<(), String> {
        let Value::Object(keywords) = schema else {
            return if schema.is_boolean() {
                Ok(())
            } else {
                Err("a schema is neither an object nor a boolean".to_owned())
            };
        };
        for (keyword, argument) in keywords {
            match keyword.as_str() {
                "$schema" | "$id" | "title" | "description" | "default" | "format" | "examples"
                | "const" => {}
                "enum" | "required" => {
                    list(argument)?;
                }
                "type" => {
                    let names = argument
                        .as_array()
                        .map_or_else(|| std::slice::from_ref(argument), Vec::as_slice);
                    if names.is_empty()
                        || names
                            .iter()
                            .any(|name| !TYPES.iter().any(|known| name == known))
                    {
                        return Err(format!("unsupported type {argument}"));
                    }
                }
                "uniqueItems" if argument.is_boolean() => {}
                "minimum" | "maximum" if argument.is_number() => {}
                "minLength" | "maxLength" | "x-maxUtf8Bytes" | "minItems" | "maxItems"
                | "minProperties" | "maxProperties" => {
                    size(argument)?;
                }
                "pattern" => {
                    self.matches(text(argument)?, "")?;
                }
                "$ref" => {
                    self.resolve(file, text(argument)?)?;
                }
                "allOf" | "anyOf" | "oneOf" => {
                    for schema in list(argument)? {
                        self.supported(file, schema)?;
                    }
                }
                "$defs" | "properties" => {
                    for schema in object(argument)?.values() {
                        self.supported(file, schema)?;
                    }
                }
                "not"
                | "if"
                | "then"
                | "else"
                | "items"
                | "contains"
                | "additionalProperties"
                | "propertyNames" => self.supported(file, argument)?,
                unknown => return Err(format!("unsupported keyword {unknown}: {argument}")),
            }
        }
        Ok(())
    }

    /// Validate `instance` against the whole document `file`.
    pub(crate) fn validate(&self, file: &str, instance: &Value) -> Result<(), String> {
        let (file, schema) = self
            .documents
            .get_key_value(file)
            .ok_or_else(|| format!("no published schema named {file}"))?;
        self.apply(file, schema, instance, "$")
    }

    fn resolve(&self, file: &str, reference: &str) -> Result<(&str, &Value), String> {
        let (document, pointer) = reference.split_once('#').unwrap_or((reference, ""));
        let target = if document.is_empty() {
            file
        } else {
            self.file_by_id
                .get(document)
                .map_or(document, String::as_str)
        };
        let (target, root) = self
            .documents
            .get_key_value(target)
            .ok_or_else(|| format!("unresolved $ref {reference}"))?;
        let schema = root
            .pointer(pointer)
            .ok_or_else(|| format!("unresolved $ref {reference}"))?;
        Ok((target, schema))
    }

    fn matches(&self, pattern: &str, text: &str) -> Result<bool, String> {
        let mut patterns = self.patterns.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(compiled) = patterns.get(pattern) {
            return Ok(compiled.is_match(text));
        }
        // A Rust string cannot hold a lone surrogate, and the regex crate refuses to name one.
        let compiled = Regex::new(&pattern.replace(r"\uD800-\uDFFF", ""))
            .map_err(|error| format!("unsupported pattern {pattern}: {error}"))?;
        let matched = compiled.is_match(text);
        patterns.insert(pattern.to_owned(), compiled);
        Ok(matched)
    }

    fn apply(&self, file: &str, schema: &Value, value: &Value, at: &str) -> Result<(), String> {
        let keywords = match schema {
            Value::Bool(true) => return Ok(()),
            Value::Bool(false) => return Err(format!("{at}: not allowed here")),
            Value::Object(keywords) => keywords,
            _ => return Err(format!("{at}: the schema is not an object or boolean")),
        };
        for (keyword, argument) in keywords {
            self.keyword(file, keywords, keyword, argument, value, at)?;
        }
        Ok(())
    }

    fn keyword(
        &self,
        file: &str,
        siblings: &Map<String, Value>,
        keyword: &str,
        argument: &Value,
        value: &Value,
        at: &str,
    ) -> Result<(), String> {
        let fail = |detail: String| Err(format!("{at}: {detail}"));
        let holds = |schema: &Value| self.apply(file, schema, value, at).is_ok();
        match keyword {
            // Annotations. `then` and `else` are applied by `if`.
            "$schema" | "$id" | "$defs" | "title" | "description" | "default" | "format"
            | "examples" | "then" | "else" => Ok(()),
            "$ref" => {
                let (file, schema) = self.resolve(file, text(argument)?)?;
                self.apply(file, schema, value, at)
            }
            "type" => {
                let named = match argument {
                    Value::Array(names) => names.iter().any(|name| is_type(name, value)),
                    name => is_type(name, value),
                };
                if named {
                    Ok(())
                } else {
                    fail(format!("{value} is not of type {argument}"))
                }
            }
            "enum" => {
                if list(argument)?.iter().any(|allowed| equal(allowed, value)) {
                    Ok(())
                } else {
                    fail(format!("{value} is not one of {argument}"))
                }
            }
            "const" => {
                if equal(argument, value) {
                    Ok(())
                } else {
                    fail(format!("{value} is not {argument}"))
                }
            }
            "allOf" => list(argument)?
                .iter()
                .try_for_each(|schema| self.apply(file, schema, value, at)),
            "anyOf" => {
                if list(argument)?.iter().any(holds) {
                    Ok(())
                } else {
                    fail("matches no anyOf branch".to_owned())
                }
            }
            "oneOf" => {
                let outcomes: Vec<_> = list(argument)?
                    .iter()
                    .map(|schema| self.apply(file, schema, value, at))
                    .collect();
                match outcomes.iter().filter(|outcome| outcome.is_ok()).count() {
                    1 => Ok(()),
                    0 => fail(format!(
                        "matches no oneOf branch ({})",
                        outcomes
                            .into_iter()
                            .filter_map(Result::err)
                            .collect::<Vec<_>>()
                            .join("; ")
                    )),
                    count => fail(format!("matches {count} oneOf branches")),
                }
            }
            "not" => {
                if holds(argument) {
                    fail(format!("matches the refused schema {argument}"))
                } else {
                    Ok(())
                }
            }
            "if" => {
                let branch = if holds(argument) { "then" } else { "else" };
                siblings
                    .get(branch)
                    .map_or(Ok(()), |schema| self.apply(file, schema, value, at))
            }
            "minimum" | "maximum" => {
                let (Value::Number(number), Value::Number(bound)) = (value, argument) else {
                    return Ok(());
                };
                let refused = if keyword == "minimum" {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
                if compare(number, bound) == Some(refused) {
                    fail(format!("{number} is outside {keyword} {bound}"))
                } else {
                    Ok(())
                }
            }
            "minLength" | "maxLength" | "x-maxUtf8Bytes" | "pattern" => {
                let Value::String(string) = value else {
                    return Ok(());
                };
                let accepted = match keyword {
                    "minLength" => string.chars().count() >= size(argument)?,
                    "maxLength" => string.chars().count() <= size(argument)?,
                    "x-maxUtf8Bytes" => string.len() <= size(argument)?,
                    _ => self.matches(text(argument)?, string)?,
                };
                if accepted {
                    Ok(())
                } else {
                    fail(format!("{value} breaks {keyword} {argument}"))
                }
            }
            "minItems" | "maxItems" | "uniqueItems" | "items" | "contains" => {
                let Value::Array(items) = value else {
                    return Ok(());
                };
                match keyword {
                    "items" => items.iter().enumerate().try_for_each(|(index, item)| {
                        self.apply(file, argument, item, &format!("{at}[{index}]"))
                    }),
                    "contains"
                        if !items
                            .iter()
                            .any(|item| self.apply(file, argument, item, at).is_ok()) =>
                    {
                        fail(format!("contains nothing matching {argument}"))
                    }
                    "minItems" if items.len() < size(argument)? => {
                        fail(format!("has fewer than {argument} items"))
                    }
                    "maxItems" if items.len() > size(argument)? => {
                        fail(format!("has more than {argument} items"))
                    }
                    "uniqueItems"
                        if argument == &Value::Bool(true)
                            && items.iter().enumerate().any(|(index, item)| {
                                items[..index].iter().any(|earlier| equal(earlier, item))
                            }) =>
                    {
                        fail("repeats an item".to_owned())
                    }
                    _ => Ok(()),
                }
            }
            "required"
            | "properties"
            | "additionalProperties"
            | "propertyNames"
            | "minProperties"
            | "maxProperties" => {
                let Value::Object(members) = value else {
                    return Ok(());
                };
                self.object_keyword(file, siblings, keyword, argument, members, at)
            }
            unknown => fail(format!("the evaluator does not know keyword {unknown}")),
        }
    }

    fn object_keyword(
        &self,
        file: &str,
        siblings: &Map<String, Value>,
        keyword: &str,
        argument: &Value,
        members: &Map<String, Value>,
        at: &str,
    ) -> Result<(), String> {
        match keyword {
            "required" => {
                for name in list(argument)? {
                    let name = text(name)?;
                    if !members.contains_key(name) {
                        return Err(format!("{at}: required field {name} is missing"));
                    }
                }
            }
            "properties" => {
                let declared = object(argument)?;
                for (name, member) in members {
                    if let Some(schema) = declared.get(name) {
                        self.apply(file, schema, member, &format!("{at}.{name}"))?;
                    }
                }
            }
            "additionalProperties" => {
                let declared = siblings.get("properties").and_then(Value::as_object);
                for (name, member) in members {
                    if declared.is_none_or(|declared| !declared.contains_key(name)) {
                        let here = format!("{at}.{name}");
                        if argument == &Value::Bool(false) {
                            return Err(format!("{here}: field is not in the published schema"));
                        }
                        self.apply(file, argument, member, &here)?;
                    }
                }
            }
            "propertyNames" => {
                for name in members.keys() {
                    let name = Value::String(name.clone());
                    self.apply(file, argument, &name, &format!("{at} (field name)"))?;
                }
            }
            "minProperties" if members.len() < size(argument)? => {
                return Err(format!("{at}: has fewer than {argument} fields"));
            }
            "maxProperties" if members.len() > size(argument)? => {
                return Err(format!("{at}: has more than {argument} fields"));
            }
            _ => {}
        }
        Ok(())
    }
}

fn is_type(name: &Value, value: &Value) -> bool {
    match name.as_str() {
        Some("null") => value.is_null(),
        Some("boolean") => value.is_boolean(),
        Some("string") => value.is_string(),
        Some("array") => value.is_array(),
        Some("object") => value.is_object(),
        Some("number") => value.is_number(),
        Some("integer") => match value {
            Value::Number(number) => {
                integer(number).is_some()
                    || number.as_f64().is_some_and(|float| float.fract() == 0.0)
            }
            _ => false,
        },
        _ => false,
    }
}

fn integer(number: &Number) -> Option<i128> {
    number
        .as_u64()
        .map(i128::from)
        .or_else(|| number.as_i64().map(i128::from))
}

fn compare(left: &Number, right: &Number) -> Option<Ordering> {
    match (integer(left), integer(right)) {
        (Some(left), Some(right)) => Some(left.cmp(&right)),
        _ => left.as_f64()?.partial_cmp(&right.as_f64()?),
    }
}

/// JSON equality: `1` and `1.0` are the same number.
fn equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => {
            compare(left, right) == Some(Ordering::Equal)
        }
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len() && left.iter().zip(right).all(|(a, b)| equal(a, b))
        }
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .all(|(name, a)| right.get(name).is_some_and(|b| equal(a, b)))
        }
        _ => left == right,
    }
}

fn text(argument: &Value) -> Result<&str, String> {
    argument
        .as_str()
        .ok_or_else(|| format!("the schema expects text, found {argument}"))
}

fn list(argument: &Value) -> Result<&Vec<Value>, String> {
    argument
        .as_array()
        .ok_or_else(|| format!("the schema expects a list, found {argument}"))
}

fn object(argument: &Value) -> Result<&Map<String, Value>, String> {
    argument
        .as_object()
        .ok_or_else(|| format!("the schema expects an object, found {argument}"))
}

fn size(argument: &Value) -> Result<usize, String> {
    argument
        .as_u64()
        .and_then(|size| usize::try_from(size).ok())
        .ok_or_else(|| format!("the schema expects a size, found {argument}"))
}
