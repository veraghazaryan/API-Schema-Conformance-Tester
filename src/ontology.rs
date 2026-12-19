use anyhow::{Result, ensure};
use rand::{Rng, SeedableRng, rngs::StdRng, seq::SliceRandom};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Deserialize, Serialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Object {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    required: Vec<String>,
    #[serde(
        default,
        rename = "x-less-than",
        skip_serializing_if = "Option::is_none"
    )]
    less_than: Option<[String; 2]>,
    #[serde(default = "default_true", rename = "additionalProperties")]
    additional: bool,
    properties: BTreeMap<String, Field>,
}
fn default_true() -> bool {
    true
}
#[derive(Clone, Deserialize, Serialize, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Field {
    Integer {
        minimum: i32,
        maximum: i32,
        example: i32,
        #[serde(default, rename = "exclusiveMinimum")]
        low_open: bool,
        #[serde(default, rename = "exclusiveMaximum")]
        high_open: bool,
        #[serde(default, rename = "enum", skip_serializing_if = "Vec::is_empty")]
        choices: Vec<i32>,
    },
    String {
        #[serde(rename = "minLength")]
        min: usize,
        #[serde(rename = "maxLength")]
        max: usize,
        example: String,
        #[serde(default, rename = "enum", skip_serializing_if = "Vec::is_empty")]
        choices: Vec<String>,
    },
    Array {
        #[serde(rename = "minItems")]
        min: usize,
        #[serde(rename = "maxItems")]
        max: usize,
        items: Box<Field>,
    },
    Object {
        #[serde(default)]
        required: Vec<String>,
        #[serde(default = "default_true", rename = "additionalProperties")]
        additional: bool,
        properties: BTreeMap<String, Field>,
    },
    Boolean {
        #[serde(default = "default_true")]
        example: bool,
    },
}
impl Field {
    fn child(&self) -> Option<Object> {
        if let Self::Object {
            required,
            additional,
            properties,
        } = self
        {
            Some(Object {
                kind: "object".into(),
                required: required.clone(),
                additional: *additional,
                properties: properties.clone(),
                less_than: None,
            })
        } else {
            None
        }
    }
    fn limits(&self) -> (i64, i64) {
        let Self::Integer {
            minimum,
            maximum,
            low_open,
            high_open,
            ..
        } = self
        else {
            unreachable!()
        };
        (
            i64::from(*minimum) + i64::from(*low_open),
            i64::from(*maximum) - i64::from(*high_open),
        )
    }
    fn sample(&self, rng: &mut StdRng) -> Value {
        match self {
            Self::Integer {
                minimum, maximum, ..
            } => json!(rng.random_range(i64::from(*minimum) - 3..=i64::from(*maximum) + 3)),
            Self::String { max, .. } => json!(
                (0..rng.random_range(0..=max + 3))
                    .map(|_| rng.random_range(b'a'..=b'z') as char)
                    .collect::<String>()
            ),
            Self::Boolean { .. } => json!(rng.random::<bool>()),
            Self::Array { items, max, .. } => Value::Array(
                (0..rng.random_range(0..=max + 1))
                    .map(|_| items.sample(rng))
                    .collect(),
            ),
            Self::Object { properties, .. } => properties
                .iter()
                .map(|(k, v)| (k.clone(), v.sample(rng)))
                .collect(),
        }
    }
    fn violation(&self, v: &Value) -> Option<&'static str> {
        match self {
            Self::Integer {
                minimum,
                maximum,
                choices,
                low_open,
                high_open,
                ..
            } => match v.as_i64() {
                None => Some("type"),
                Some(n) if n < i64::from(*minimum) => Some("minimum"),
                Some(n) if n > i64::from(*maximum) => Some("maximum"),
                Some(n) if *low_open && n == i64::from(*minimum) => Some("exclusiveMinimum"),
                Some(n) if *high_open && n == i64::from(*maximum) => Some("exclusiveMaximum"),
                Some(n) if !choices.is_empty() && !choices.contains(&(n as i32)) => Some("enum"),
                _ => None,
            },
            Self::String {
                min, max, choices, ..
            } => match v.as_str() {
                None => Some("type"),
                Some(s) if s.chars().count() < *min => Some("minLength"),
                Some(s) if s.chars().count() > *max => Some("maxLength"),
                Some(s) if !choices.is_empty() && !choices.iter().any(|x| x == s) => Some("enum"),
                _ => None,
            },
            Self::Array { min, max, .. } => match v.as_array() {
                None => Some("type"),
                Some(a) if a.len() < *min => Some("minItems"),
                Some(a) if a.len() > *max => Some("maxItems"),
                _ => None,
            },
            Self::Object { .. } => (!v.is_object()).then_some("type"),
            Self::Boolean { .. } => (!v.is_boolean()).then_some("type"),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Violation {
    pub field: String,
    pub rule: &'static str,
}
impl Object {
    fn check(&self) -> Result<()> {
        ensure!(
            self.kind == "object" && !self.properties.is_empty() && self.properties.len() <= 32,
            "expected object with 1..32 fields"
        );
        ensure!(
            self.required
                .iter()
                .all(|k| self.properties.contains_key(k)),
            "unknown required field"
        );
        ensure!(
            self.required
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == self.required.len(),
            "duplicate required field"
        );
        for (key, f) in &self.properties {
            ensure!(
                !key.is_empty() && key.len() <= 128 && !key.chars().any(char::is_control),
                "field names must have 1..128 bytes"
            );
            if let Some(child) = f.child() {
                child.check()?;
            }
            if let Field::Array { min, max, .. } = f {
                ensure!(min <= max && *max <= 8, "invalid array limits");
            }
            let scalar = if let Field::Array { items, .. } = f {
                items.as_ref()
            } else {
                f
            };
            let variants = match scalar {
                Field::Integer { choices, .. } => json!(choices),
                Field::String { choices, max, .. } => {
                    ensure!(*max <= 256, "string limit exceeds 256");
                    json!(choices)
                }
                _ => json!([]),
            };
            for v in variants.as_array().unwrap() {
                ensure!(scalar.violation(v).is_none(), "invalid enum member");
            }
            ensure!(
                scalar.violation(&scalar.example()).is_none(),
                "invalid scalar example"
            );
            ensure!(
                f.violation(&f.example()).is_none(),
                "invalid example or bounds for {key}"
            );
        }
        if let Some([left, right]) = &self.less_than {
            ensure!(
                self.required.contains(left) && self.required.contains(right),
                "order requires two required properties"
            );
            let (Some(Field::Integer { example: a, .. }), Some(Field::Integer { example: b, .. })) =
                (self.properties.get(left), self.properties.get(right))
            else {
                anyhow::bail!("order requires integers")
            };
            for name in [left, right] {
                ensure!(
                    matches!(&self.properties[name],Field::Integer{choices,..} if choices.is_empty()),
                    "order operands cannot have enums"
                );
            }
            ensure!(a < b, "examples must satisfy x-less-than");
        }
        Ok(())
    }
    pub fn draw(&self, case: &mut Case, rng: &mut StdRng) {
        case.body[&case.field] = self.properties[&case.field].sample(rng);
    }
    pub fn field_names(&self) -> impl Iterator<Item = &String> {
        self.properties.keys()
    }
    pub fn accepts(&self, v: &Value) -> bool {
        self.violations(v).is_empty()
    }
    pub fn violations(&self, v: &Value) -> Vec<Violation> {
        if !v.is_object() {
            return vec![Violation {
                field: String::new(),
                rule: "type",
            }];
        }
        let mut failures: Vec<_> = self
            .properties
            .iter()
            .filter_map(|(key, f)| {
                let rule = match v.get(key) {
                    Some(value) => f.violation(value),
                    None => self.required.contains(key).then_some("required"),
                }?;
                Some(Violation {
                    field: key.clone(),
                    rule,
                })
            })
            .collect();
        for (key, f) in &self.properties {
            if let Some(nested) = f.child()
                && v[key].is_object()
            {
                for mut failure in nested.violations(&v[key]) {
                    failure.field = format!("{key}/{}", failure.field);
                    failures.push(failure);
                }
            }
            if let Field::Array { items, max, .. } = f
                && let Some(values) = v[key].as_array()
                && values.len() <= *max
                && let Some((i, rule)) = values
                    .iter()
                    .enumerate()
                    .find_map(|(i, item)| items.violation(item).map(|rule| (i, rule)))
            {
                failures.push(Violation {
                    field: format!("{key}/{i}"),
                    rule,
                });
            }
        }
        if !self.additional
            && v.as_object()
                .unwrap()
                .keys()
                .any(|k| !self.properties.contains_key(k))
        {
            failures.push(Violation {
                field: String::new(),
                rule: "additionalProperties",
            });
        }
        if let Some([left, right]) = &self.less_than
            && let (Some(a), Some(b)) = (v[left].as_i64(), v[right].as_i64())
            && a >= b
            && !failures
                .iter()
                .any(|f| f.field == *left || f.field == *right)
        {
            failures.push(Violation {
                field: left.clone(),
                rule: "x-less-than",
            });
        }
        failures
    }
}
impl Field {
    fn example(&self) -> Value {
        match self {
            Self::Integer { example, .. } => json!(example),
            Self::String { example, .. } => json!(example),
            Self::Boolean { example } => json!(example),
            Self::Array { items, min, .. } => Value::Array(vec![items.example(); *min]),
            Self::Object { .. } => self
                .child()
                .unwrap()
                .properties
                .iter()
                .map(|(k, v)| (k.clone(), v.example()))
                .collect(),
        }
    }
}
#[derive(Debug, PartialEq, Serialize)]
pub struct Contract {
    pub path: String,
    pub method: &'static str,
    pub request: Object,
    pub response: Object,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Strategy {
    Random,
    Boundary,
    Ontology,
}

#[derive(Debug, Serialize)]
pub struct Predicate {
    pub scope: &'static str,
    pub path: Vec<String>,
    pub keyword: String,
    pub operand: Value,
    pub targets: Vec<usize>,
}
fn predicates(
    scope: &'static str,
    node: &Value,
    path: &mut Vec<String>,
    rules: &[SelectedRule],
    out: &mut Vec<Predicate>,
) {
    for (key, operand) in node.as_object().unwrap() {
        match key.as_str() {
            "example" => continue,
            "properties" => {
                for (name, field) in operand.as_object().unwrap() {
                    path.push(name.clone());
                    predicates(scope, field, path, rules, out);
                    path.pop();
                }
                continue;
            }
            "items" => {
                path.push("[]".into());
                predicates(scope, operand, path, rules, out);
                path.pop();
                continue;
            }
            _ => {}
        }
        let targets = rules
            .iter()
            .filter(|r| {
                if scope == "response" {
                    return r.expected == 200;
                }
                let c = &r.case;
                if c.rule == "random" {
                    return path.first().is_some_and(|f| c.fields.contains(f))
                        || (key == "x-less-than"
                            && operand
                                .as_array()
                                .is_some_and(|a| a.iter().any(|k| k == &c.field)));
                }
                let location = path.first().is_none_or(|f| c.fields.contains(f))
                    && (path.len() < 2 || path[1] == "[]" || c.field == path.join("/"));
                location
                    && match key.as_str() {
                        "type" => {
                            if path.is_empty() {
                                return false;
                            }
                            if path.get(1).is_some_and(|p| p == "[]") {
                                return matches!(c.rule, "items" | "wrongType" | "false" | "true");
                            }
                            if path.len() == 1
                                && c.fields.first() != Some(&c.field)
                                && c.rule != "pair"
                            {
                                return false;
                            }
                            matches!(c.rule, "type" | "wrongType" | "pair" | "true" | "false")
                        }
                        "additionalProperties" => {
                            c.rule == "additionalProperties"
                                && (path.is_empty() == c.fields.is_empty())
                        }
                        "required" => {
                            matches!(c.rule, "required" | "optional")
                                && (path.is_empty() == (c.fields.first() == Some(&c.field)))
                        }
                        "x-less-than" => matches!(c.rule, "x-less-than" | "equalOperands"),
                        "minimum" | "exclusiveMinimum" => matches!(c.rule, "minimum" | "atMinimum"),
                        "maximum" | "exclusiveMaximum" => matches!(c.rule, "maximum" | "atMaximum"),
                        _ => {
                            key == c.rule
                                || c.rule
                                    .strip_prefix("at")
                                    .is_some_and(|n| n.eq_ignore_ascii_case(key))
                        }
                    }
            })
            .map(|r| r.mutation_id)
            .collect();
        out.push(Predicate {
            scope,
            path: path.clone(),
            keyword: key.clone(),
            operand: operand.clone(),
            targets,
        });
    }
}
#[derive(Serialize, Debug)]
pub struct SelectedRule {
    pub mutation_id: usize,
    pub case: Case,
    pub expected: u16,
    pub violations: Vec<Violation>,
}
#[derive(Serialize)]
pub struct Model<'a> {
    version: u8,
    strategy: Strategy,
    predicates: Vec<Predicate>,
    validation: Value,
    method: &'static str,
    contract: &'a Contract,
    extended: bool,
    pairs: bool,
    pub rules: Vec<SelectedRule>,
}
impl Contract {
    pub fn model(&self, extended: bool, pairs: bool) -> Model<'_> {
        self.select(Strategy::Ontology, extended, pairs)
    }
    pub fn select(&self, strategy: Strategy, extended: bool, pairs: bool) -> Model<'_> {
        let mut cases = plan(
            &self.request,
            extended || strategy == Strategy::Boundary,
            pairs && strategy == Strategy::Ontology,
        );
        match strategy {
            Strategy::Ontology => {}
            Strategy::Boundary => cases.retain(|c| {
                matches!(
                    c.rule,
                    "control"
                        | "minimum"
                        | "maximum"
                        | "minLength"
                        | "maxLength"
                        | "minItems"
                        | "maxItems"
                        | "false"
                        | "true"
                ) || c.rule.starts_with("at")
            }),
            Strategy::Random => {
                cases.truncate(1);
                let base = cases[0].body.clone();
                for key in self.request.field_names() {
                    cases.push(Case {
                        fields:vec![key.clone()],
                        field:key.clone(),
                        rule:"random",
                        reason:"Sample one property with replacement and validate the resulting object.",
                        body:base.clone(),
                    });
                }
            }
        }
        let rules: Vec<_> = cases
            .into_iter()
            .enumerate()
            .map(|(mutation_id, case)| {
                let violations = self.request.violations(&case.body);
                let expected = if violations.is_empty() { 200 } else { 422 };
                SelectedRule {
                    mutation_id,
                    case,
                    expected,
                    violations,
                }
            })
            .collect();
        let mut facts = Vec::new();
        for (scope, obj) in [("request", &self.request), ("response", &self.response)] {
            predicates(scope, &json!(obj), &mut vec![], &rules, &mut facts);
        }
        Model {
            version: 1,
            strategy,
            predicates: facts,
            validation: json!({"valid_request":200,"invalid_request":422,"success_media":"application/json","success_schema":"response","rejection_body":"unchecked","random_expectation":"recompute after each draw"}),
            method: self.method,
            contract: self,
            extended,
            pairs,
            rules,
        }
    }
}
// Validate structural limits before recursive deserialization or expanding examples.
fn check_shape(node: &Value, depth: usize, total: &mut usize) -> Result<()> {
    if let Some(v) = node.get("enum") {
        let list = v
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("expected enum array"))?;
        ensure!(
            (1..=32).contains(&list.len())
                && list.iter().enumerate().all(|(i, x)| !list[..i].contains(x)),
            "empty, oversized or duplicate enum"
        );
    }
    match node["type"].as_str() {
        Some("object") => {
            ensure!(depth < 2, "only one nested level");
            if let Some(r) = node.get("required") {
                ensure!(
                    r.as_array().is_some_and(|a| !a.is_empty()),
                    "invalid required"
                );
            }
            let props = node["properties"]
                .as_object()
                .ok_or_else(|| anyhow::anyhow!("missing properties"))?;
            *total += props.len();
            ensure!(*total <= 32, "at most 32 properties per schema");
            for child in props.values() {
                check_shape(child, depth + 1, total)?;
            }
        }
        Some("array") => {
            ensure!(depth == 1, "only top-level arrays");
            check_shape(&node["items"], depth + 1, total)?;
        }
        Some("string" | "integer" | "boolean") => {}
        _ => anyhow::bail!("unsupported schema type"),
    }
    Ok(())
}
pub fn parse(input: &str) -> Result<Contract> {
    ensure!(input.len() <= 1_048_576, "contract exceeds 1 MiB");
    let doc: serde_yaml::Value = match serde_json::from_str(input) {
        Ok(v) => v,
        Err(_) => serde_yaml::from_str(input)?,
    };
    let d = serde_json::to_value(doc)?;
    ensure!(
        d["openapi"]
            .as_str()
            .and_then(|v| v.strip_prefix("3.0."))
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit())),
        "expected OpenAPI 3.0.x"
    );
    let paths = d["paths"]
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("missing paths"))?;
    ensure!(paths.len() == 1, "expected one operation");
    let (route, path) = paths.iter().next().unwrap();
    let method = match (path.get("post"), path.get("put")) {
        (Some(_), None) => "POST",
        (None, Some(_)) => "PUT",
        _ => anyhow::bail!("expected one POST or PUT"),
    };
    ensure!(
        route.starts_with('/')
            && route.len() <= 256
            && route[1..].split('/').all(|part| !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))),
        "expected a literal POST path"
    );
    let op = &path[method.to_lowercase()];
    for node in [&d, path, op] {
        for key in ["parameters", "security", "$ref"] {
            ensure!(node.get(key).is_none(), "unsupported {key}");
        }
    }
    let only = |node: &Value, allowed: &[&str]| -> Result<()> {
        let map = node
            .as_object()
            .ok_or_else(|| anyhow::anyhow!("expected object with {allowed:?}"))?;
        for key in map.keys() {
            ensure!(allowed.contains(&key.as_str()), "unsupported key {key}");
        }
        Ok(())
    };
    only(
        path,
        &[&method.to_lowercase(), "summary", "description", "servers"],
    )?;
    only(
        op,
        &[
            "summary",
            "description",
            "tags",
            "operationId",
            "deprecated",
            "servers",
            "requestBody",
            "responses",
            "externalDocs",
        ],
    )?;
    let responses = &op["responses"];
    only(responses, &["200", "422"])?;
    only(&responses["422"], &["description"])?;
    only(&responses["200"], &["description", "content"])?;
    for status in ["200", "422"] {
        ensure!(
            responses[status]["description"].is_string(),
            "missing {status} description"
        );
    }
    only(&op["requestBody"], &["description", "required", "content"])?;
    ensure!(
        op["requestBody"]["required"] == true,
        "expected required request body"
    );
    let schema = |node: &Value| -> Result<Object> {
        only(&node["content"], &["application/json"])?;
        let media = &node["content"]["application/json"];
        only(media, &["schema", "example", "examples"])?;
        let mut raw = &media["schema"];
        if let Some(reference) = raw.get("$ref") {
            only(raw, &["$ref"])?;
            let name = reference
                .as_str()
                .and_then(|r| r.strip_prefix("#/components/schemas/"))
                .filter(|n| !n.is_empty() && !n.contains(['/', '~']))
                .ok_or_else(|| anyhow::anyhow!("expected local schema reference"))?;
            raw = &d["components"]["schemas"][name];
        }
        ensure!(
            raw.get("x-less-than").is_none_or(Value::is_array),
            "expected x-less-than pair"
        );
        if let Some(required) = raw.get("required") {
            ensure!(
                required.as_array().is_some_and(|v| !v.is_empty()),
                "required must be nonempty when present"
            );
        }
        check_shape(raw, 0, &mut 0)?;
        let mut obj: Object = serde_json::from_value(raw.clone())?;
        obj.required.sort();
        obj.check()?;
        Ok(obj)
    };
    Ok(Contract {
        method,
        path: route.clone(),
        request: schema(&op["requestBody"])?,
        response: schema(&op["responses"]["200"])?,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Case {
    pub fields: Vec<String>,
    pub reason: &'static str,
    pub field: String,
    pub rule: &'static str,
    pub body: Value,
}
pub fn round(obj: &Object, rng: &mut StdRng) -> Vec<Case> {
    generate(obj, rng, false)
}
pub fn generate(obj: &Object, rng: &mut StdRng, extended: bool) -> Vec<Case> {
    let mut cases = plan(obj, extended, false);
    cases.shuffle(rng);
    cases
}

pub fn plan(obj: &Object, extended: bool, pairs: bool) -> Vec<Case> {
    let base: Value = obj
        .properties
        .iter()
        .map(|(k, f)| (k.clone(), f.example()))
        .collect();
    let mut cases = vec![Case {
        fields: vec![],
        reason: "All examples satisfy the object constraints",
        field: String::new(),
        rule: "control",
        body: base.clone(),
    }];
    for (k, f) in &obj.properties {
        let mut add = |rule, value: Option<Value>| {
            let mut body = base.clone();
            if let Some(v) = value {
                body[k] = v;
            } else {
                body.as_object_mut().unwrap().remove(k);
            }
            cases.push(Case {
                fields: vec![k.clone()],
                reason: match rule {
                    "enum" => "In-range value outside the allowed set",
                    "minItems" | "maxItems" => "Cross the allowed array length",
                    "required" => "Required membership selects omission",
                    "optional" => "Optional membership permits omission",
                    "type" => "Non-nullable property selects null",
                    "wrongType" => "Declared type selects an incompatible scalar",
                    "false" | "true" => "Exercise the opposite of the Boolean example",
                    "minimum" | "minLength" => "Probe immediately below the lower bound",
                    "maximum" | "maxLength" => "Probe immediately above the upper bound",
                    _ => "Exercise an inclusive endpoint",
                },
                field: k.clone(),
                rule,
                body,
            });
        };
        if obj.required.contains(k) {
            add("required", None);
        }
        add("type", Some(Value::Null));
        if extended {
            if !obj.required.contains(k) {
                add("optional", None);
            }
            add(
                "wrongType",
                Some(if matches!(f, Field::String { .. }) {
                    json!(123)
                } else {
                    json!("1")
                }),
            );
            match f {
                Field::Integer { .. } => {
                    let (minimum, maximum) = f.limits();
                    add("atMinimum", Some(json!(minimum)));
                    if maximum != minimum {
                        add("atMaximum", Some(json!(maximum)));
                    }
                }
                Field::String { min, max, .. } => {
                    add("atMinLength", Some(json!("é".repeat(*min))));
                    if min != max {
                        add("atMaxLength", Some(json!("é".repeat(*max))));
                    }
                }
                Field::Array { min, max, items } => {
                    add(
                        "atMinItems",
                        Some(Value::Array(vec![items.example(); *min])),
                    );
                    add(
                        "atMaxItems",
                        Some(Value::Array(vec![items.example(); *max])),
                    );
                }
                Field::Object { .. } => {}
                Field::Boolean { example } => add(
                    if *example { "false" } else { "true" },
                    Some(json!(!example)),
                ),
            }
        }
        match f {
            Field::Integer { choices, .. } => {
                let (lo, hi) = f.limits();
                add("minimum", Some(json!(lo - 1)));
                add("maximum", Some(json!(hi + 1)));
                if !choices.is_empty()
                    && let Some(n) = (lo..=hi).take(33).find(|x| !choices.contains(&(*x as i32)))
                {
                    add("enum", Some(json!(n)));
                }
            }
            Field::Array { items, min, max } => {
                if *min > 0 {
                    add(
                        "minItems",
                        Some(Value::Array(vec![items.example(); *min - 1])),
                    );
                }
                add(
                    "maxItems",
                    Some(Value::Array(vec![items.example(); *max + 1])),
                );
                if *max > 0 {
                    let mut values = vec![items.example(); (*min).max(1)];
                    // Apply the ordinary scalar operators to the first item at a legal length.
                    let item = Object {
                        kind: "object".into(),
                        required: vec![],
                        additional: true,
                        less_than: None,
                        properties: BTreeMap::from([(k.clone(), items.as_ref().clone())]),
                    };
                    for probe in plan(&item, extended, false).into_iter().skip(1) {
                        if probe.rule == "optional" {
                            continue;
                        }
                        values[0] = probe.body[k].clone();
                        let mut body = base.clone();
                        body[k] = Value::Array(values.clone());
                        cases.push(Case {
                            body,
                            fields: vec![k.clone()],
                            field: format!("{k}/0"),
                            rule: if probe.rule == "type" {
                                "items"
                            } else {
                                probe.rule
                            },
                            reason: probe.reason,
                        });
                    }
                }
            }
            Field::Object { .. } => {
                for child in plan(&f.child().unwrap(), extended, false)
                    .into_iter()
                    .skip(1)
                {
                    let mut body = base.clone();
                    body[k] = child.body;
                    cases.push(Case {
                        body,
                        field: format!("{k}/{}", child.field),
                        fields: vec![k.clone()],
                        rule: child.rule,
                        reason: child.reason,
                    });
                }
            }
            Field::String {
                min, max, choices, ..
            } => {
                if !choices.is_empty() && *max > 0 {
                    let n = (*min).max(1);
                    if let Some(s) = (b'A'..=b'z')
                        .map(|c| (c as char).to_string().repeat(n))
                        .find(|s| !choices.contains(s))
                    {
                        add("enum", Some(json!(s)));
                    }
                }
                if *min > 0 {
                    add("minLength", Some(json!("a".repeat(min - 1))));
                }
                add("maxLength", Some(json!("a".repeat(max + 1))));
            }
            Field::Boolean { .. } => {}
        }
    }
    if !obj.additional {
        let mut body = base.clone();
        let mut extra = "_extra".to_string();
        while obj.properties.contains_key(&extra) {
            extra.push('_');
        }
        body[&extra] = json!(true);
        cases.push(Case {
            field: extra,
            fields: vec![],
            rule: "additionalProperties",
            reason: "Closed object forbids an undeclared key",
            body,
        });
    }
    if let Some([a, b]) = &obj.less_than
        && let (left_min, maximum) = obj.properties[a].limits()
        && let (minimum, _) = obj.properties[b].limits()
        && maximum >= minimum
    {
        let mut body = base.clone();
        body[a] = json!(maximum);
        body[b] = json!(minimum);
        cases.push(Case {
            field: format!("{a}, {b}"),
            fields: vec![a.clone(), b.clone()],
            rule: "x-less-than",
            reason: "In-range endpoints violate strict order",
            body,
        });
        if extended && pairs && maximum > minimum {
            // Ordered examples guarantee that the right maximum exceeds the left minimum.
            let shared = left_min.max(minimum);
            let mut body = base.clone();
            body[a] = json!(shared);
            body[b] = json!(shared);
            cases.push(Case {
                field: format!("{a}, {b}"),
                fields: vec![a.clone(), b.clone()],
                rule: "equalOperands",
                reason: "Equality distinguishes strict order from non-strict order",
                body,
            });
        }
    }
    if pairs {
        let keys: Vec<_> = obj.field_names().collect();
        for pair in keys.windows(2).take(8) {
            let [a, b] = [pair[0], pair[1]];
            let mut body = base.clone();
            body[a] = Value::Null;
            body[b] = Value::Null;
            cases.push(Case {
                field: format!("{a}, {b}"),
                fields: vec![a.clone(), b.clone()],
                rule: "pair",
                reason: "Adjacent declared properties both disallow null",
                body,
            });
        }
    }

    cases
}
pub fn seeded(seed: u64) -> StdRng {
    StdRng::seed_from_u64(seed)
}
#[cfg(test)]
mod tests {
    use super::*;
    const DATA: &str = include_str!("../demo.yaml");
    #[test]
    fn formats() {
        let v: Value = serde_yaml::from_str(DATA).unwrap();
        assert_eq!(parse(DATA).unwrap(), parse(&v.to_string()).unwrap());
    }
    #[test]
    fn constraints() {
        for replacement in ["minimum: 3", "minimum: 1, multipleOf: 2"] {
            assert!(parse(&DATA.replace("minimum: 1", replacement)).is_err());
        }
    }
    #[test]
    fn coverage() {
        let o = parse(DATA).unwrap().request;
        let cases = round(&o, &mut seeded(7));
        assert_eq!(cases, round(&o, &mut seeded(7)));
        assert_eq!(cases.len(), 9);
        for c in cases {
            assert_eq!(o.accepts(&c.body), c.rule == "control");
        }
    }

    #[test]
    fn unicode_and_optional_fields() {
        let input = include_str!("../demo.yaml").replace("[name, count]", "[name]");
        let obj = parse(&input).unwrap().request;
        assert!(obj.accepts(&json!({"name":"Հայաստան"})));
        assert!(!obj.accepts(&json!({"name":"Հայաստան!"})));
        assert!(!obj.accepts(&json!({"name":"Ada","count":null})));
        assert!(parse(&input.replace("[name]", "[unknown]")).is_err());
    }

    #[test]
    fn rejects_ambiguous_or_unsupported_rules() {
        for (from, to) in [
            ("3.0.3", "3.0.x"),
            ("[name, count]", "[count, count]"),
            ("[ok]", "[]"),
            ("required: true", "required: false"),
            ("type: boolean", "type: boolean, nullable: true"),
            (
                "description: Invalid ticket",
                "description: Invalid ticket, content: {}",
            ),
            ("minimum: 1", "minimum: 0, minimum: 1"),
            ("post:", "post:\n      parameters: []"),
            ("maxLength: 8", "maxLength: 257"),
        ] {
            assert!(parse(&DATA.replace(from, to)).is_err(), "{to}");
        }
    }
    #[test]
    fn extended_witnesses() {
        let input = DATA
            .replace("required: [name, count]", "")
            .replace(
                "minimum: 1, maximum: 5",
                "minimum: -2147483648, maximum: 2147483647",
            )
            .replace("minLength: 1", "minLength: 0")
            .replace(
                "properties:\n                name",
                "properties:\n                active: {type: boolean}\n                name",
            );
        let obj = parse(&input).unwrap().request;
        let cases = generate(&obj, &mut seeded(2), true);
        assert_eq!(cases.len(), 18);
        for c in cases {
            let violations = obj.violations(&c.body);
            match c.rule {
                "control" | "optional" | "atMinimum" | "atMaximum" | "atMinLength"
                | "atMaxLength" | "false" => assert!(violations.is_empty()),
                rule => assert_eq!(
                    violations,
                    vec![Violation {
                        field: c.field,
                        rule: if rule == "wrongType" { "type" } else { rule }
                    }]
                ),
            }
        }
    }

    const RANGE: &str = include_str!("../ranges.yaml");
    #[test]
    fn relational_constraints_and_pair_limit() {
        let c = parse(RANGE).unwrap();
        for (start, end, rule) in [
            (0, 1, None),
            (4, 4, Some("x-less-than")),
            (5, 4, Some("x-less-than")),
            (11, 4, Some("maximum")),
        ] {
            let failures = c.request.violations(&json!({"start":start,"end":end}));
            assert_eq!(
                failures.into_iter().map(|f| f.rule).collect::<Vec<_>>(),
                rule.into_iter().collect::<Vec<_>>()
            );
        }
        let mut many = c.request;
        for i in 0..20 {
            many.properties
                .insert(format!("b{i}"), Field::Boolean { example: true });
        }
        let cases = plan(&many, false, true);
        let pairs: Vec<_> = cases.iter().filter(|c| c.rule == "pair").collect();
        assert_eq!(pairs.len(), 8);
        for case in pairs {
            assert_eq!(many.violations(&case.body).len(), 2);
        }
    }
    #[test]
    fn equality_uses_intersection_and_skips_disjoint_bounds() {
        for (min, max, expected) in [(2, 10, Some(2)), (0, 0, None), (0, 1, None)] {
            let spec = RANGE
                .replace(
                    "minimum: 0, maximum: 10, example: 2",
                    &format!("minimum: {min}, maximum: {max}, example: {min}"),
                )
                .replace(
                    "minimum: 0, maximum: 10, example: 6",
                    "minimum: 1, maximum: 10, example: 6",
                );
            let contract = parse(&spec).unwrap();
            let model = contract.model(true, true);
            let equal = model.rules.iter().find(|r| r.case.rule == "equalOperands");
            assert_eq!(
                equal.map(|r| r.case.body["start"].clone()),
                expected.map(|n| json!(n))
            );
            if let Some(r) = equal {
                assert_eq!(r.case.body["start"], r.case.body["end"]);
                assert_eq!(r.violations.len(), 1);
                assert_eq!(r.violations[0].rule, "x-less-than");
                assert_eq!(r.expected, 422);
            }
        }
    }
    #[test]
    fn boolean_examples_select_the_opposite() {
        let obj: Object = serde_json::from_value(
            json!({"type":"object","properties":{"enabled":{"type":"boolean","example":false}}}),
        )
        .unwrap();
        let cases = plan(&obj, true, false);
        assert_eq!(cases[0].body["enabled"], false);
        assert!(
            cases
                .iter()
                .any(|c| c.rule == "true" && c.body["enabled"] == true)
        );
    }
    #[test]
    fn rejects_invalid_relationships_refs_and_paths() {
        for (a, b) in [
            ("x-less-than: [start, end]", "x-less-than: [end, start]"),
            ("required: [start, end]", "required: [start]"),
            ("#/components/schemas/Interval", "other.yaml"),
            ("/ranges:", "/../ranges:"),
            ("/ranges:", "//ranges:"),
            ("/ranges:", "/ranges?x:"),
        ] {
            assert!(parse(&RANGE.replace(a, b)).is_err(), "{b}");
        }
    }
}
