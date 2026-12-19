use api_schema_tester::{
    lab::{Config, embedded},
    ontology::{Strategy, parse},
    runner::Options,
};
use clap::Parser;
use serde_json::{Value, json};
const SPEC: &str = include_str!("../profile.yaml");
const TICKETS: &str = include_str!("../demo.yaml");
const INTERVAL: &str = include_str!("../ranges.yaml");
#[test]
fn profile_inference_and_trace() {
    let c = parse(SPEC).unwrap();
    let model = c.model(true, true);
    assert_eq!(c.method, "PUT");
    assert_eq!(model.rules[0].expected, 200);
    for (key, val, field, reason) in [
        ("level", json!(0), "level", "exclusiveMinimum"),
        ("level", json!(5), "level", "exclusiveMaximum"),
        ("level", json!(2), "level", "enum"),
        ("role", json!("admin"), "role", "enum"),
        ("tags", json!([1, 0]), "tags/1", "minimum"),
        ("tags", json!([]), "tags", "minItems"),
        ("tags", json!([1, 1, 1, 1]), "tags", "maxItems"),
        ("preferences", json!({}), "preferences/alerts", "required"),
        (
            "preferences",
            json!({"alerts":1}),
            "preferences/alerts",
            "type",
        ),
    ] {
        let mut body = model.rules[0].case.body.clone();
        body[key] = val;
        let failed = c.request.violations(&body);
        assert_eq!(failed.len(), 1);
        assert_eq!((failed[0].field.as_str(), failed[0].rule), (field, reason));
    }
    let data = json!(model);
    for keyword in ["enum", "minItems", "exclusiveMaximum", "required"] {
        assert!(
            data["predicates"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["scope"] == "request"
                    && p["keyword"] == keyword
                    && !p["targets"].as_array().unwrap().is_empty())
        );
    }
    for name in ["preferences/alerts", "tags", "tags/0", "role", "level"] {
        assert!(
            model
                .rules
                .iter()
                .any(|r| r.case.field == name && r.expected == 422)
        );
    }
}
#[test]
fn reject_unmodeled_constraints() {
    for (key, bad) in [
        ("put:", "patch:"),
        ("put:", "get: {}\n    put:"),
        ("maxItems: 3", "maxItems: 9"),
        ("minItems: 1", "uniqueItems: true"),
        ("enum: [1, 3]", "enum: [1, 1]"),
        ("enum: [1, 3]", "enum: []"),
        ("enum: [1, 3]", "enum: [1, 5]"),
        ("type: integer, minimum: 1", "type: array, minimum: 1"),
        ("role: {type: string", "role: {type: number"),
        ("alerts: {type: boolean", "alerts: {type: object"),
    ] {
        assert!(parse(&SPEC.replace(key, bad)).is_err(), "{bad}");
    }
}
#[test]
fn lab_input_restrictions() {
    let mut v = json!({"spec":TICKETS,"strategy":"random","seed":42,"cases":12,"rate":50,"concurrency":1,"correct":true,"pairs":false,"extended":false});
    let allowed =
        |v: &Value| serde_json::from_value::<Config>(v.clone()).is_ok_and(|c| c.prepare().is_ok());
    assert!(allowed(&v));
    for (k, bad) in [
        ("target", json!("127.0.0.1:1")),
        ("spec", json!(SPEC)),
        ("spec", json!(TICKETS.replace("/tickets", "/other"))),
        ("rate", json!(0)),
        ("cases", json!(501)),
        ("concurrency", json!(9)),
        ("strategy", json!("custom")),
    ] {
        let saved = v.clone();
        v[k] = bad;
        assert!(!allowed(&v));
        v = saved;
    }
}
#[tokio::test]
async fn random_is_reproducible_and_changes_values() {
    let mut opt = Options::parse_from([
        "test",
        "--strategy",
        "random",
        "--cases",
        "20",
        "--rate",
        "200",
    ]);
    let a = embedded(parse(TICKETS).unwrap(), &opt, true, None)
        .await
        .unwrap();
    opt.concurrency = 1;
    let b = embedded(parse(TICKETS).unwrap(), &opt, true, None)
        .await
        .unwrap();
    assert_eq!(a, b);
    assert_eq!((a.errors, a.faults), (0, 0));
    assert!(a.observations.iter().all(|o| o.sampled.is_some()));
    assert!(a.observations.iter().any(|x| {
        a.observations
            .iter()
            .any(|y| x.field == y.field && x.sampled != y.sampled)
    }));
    opt.seed += 1;
    let c = embedded(parse(TICKETS).unwrap(), &opt, true, None)
        .await
        .unwrap();
    assert_ne!(a.observations, c.observations);
}
#[tokio::test]
async fn full_plans_and_paired_controls() {
    for (spec, expected) in [(TICKETS, 3), (INTERVAL, 2)] {
        let c = parse(spec).unwrap();
        let mut opt = Options::parse_from(["test", "--rate", "200", "--extended", "--pairs"]);
        let model = c.select(Strategy::Ontology, true, true);
        opt.cases = model.rules.len() as u32;
        for correct in [true, false] {
            let r = embedded(parse(spec).unwrap(), &opt, correct, None)
                .await
                .unwrap();
            assert_eq!(r.faults, if correct { 0 } else { expected });
            assert_eq!(r.errors, 0);
            for o in r.observations {
                assert_eq!(o.request_violations, model.rules[o.mutation_id].violations);
            }
        }
        opt.strategy = Strategy::Boundary;
        let boundaries = c.select(opt.strategy, false, false);
        assert_eq!(boundaries.rules.len(), 9);
        opt.cases = 9;
        let report = embedded(c, &opt, false, None).await.unwrap();
        assert_eq!(report.faults, if spec == TICKETS { 3 } else { 0 });
    }
}
#[test]
fn archived_trials_are_balanced_and_consistent() {
    let data: Value =
        serde_json::from_str(include_str!("../experiments/reference/results.json")).unwrap();
    let trials = data["trials"].as_array().unwrap();
    assert_eq!(trials.len(), 42);
    assert_eq!(
        include_str!("../experiments/reference/trials.csv")
            .lines()
            .count(),
        43
    );
    for group in data["summary"].as_array().unwrap() {
        let rows: Vec<_> = trials
            .iter()
            .filter(|t| t["path"] == group["path"] && t["strategy"] == group["strategy"])
            .collect();
        assert_eq!(rows.len(), 7);
        let mut total = 0.;
        for (r, seed) in rows.iter().zip(data["seeds"].as_array().unwrap()) {
            assert_eq!(r["budget"], 12);
            assert_eq!(r["seed"], *seed);
            let n = r["detected"].as_array().unwrap().len() as u64;
            assert_eq!(n + r["false_negatives"].as_u64().unwrap(), r["defects"]);
            assert!(n <= r["observations"].as_u64().unwrap());
            assert_eq!(n == 0, r["first"].is_null());
            total += n as f64 / r["defects"].as_f64().unwrap();
        }
        assert!((total / 7. - group["detection_rate"]["mean"].as_f64().unwrap()).abs() < 1e-10);
    }
}
