//! Local toy services and a paired experiment. The contract oracle never reads fixture labels.
use crate::{
    demo,
    ontology::{Contract, Strategy, parse},
    ranges,
    runner::{self, Options, Report},
};
use anyhow::{Result, ensure};
use axum::{Json, Router, http::StatusCode, routing::post};
use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::atomic::AtomicU32, time::Instant};

async fn correct_ticket(Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    if body["name"]
        .as_str()
        .is_some_and(|s| (1..=8).contains(&s.chars().count()))
        && body["count"].as_i64().is_some_and(|n| (1..=5).contains(&n))
    {
        (StatusCode::OK, Json(json!({"ok":true})))
    } else {
        (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({})))
    }
}
async fn faulty_interval(Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    // Two independent defects: allow equality and ignore undeclared keys.
    if let (Some(a), Some(b)) = (body["start"].as_i64(), body["end"].as_i64())
        && a >= 0
        && a <= b
        && b <= 10
    {
        return (StatusCode::OK, Json(json!({"width":(b-a).max(1)})));
    }
    (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({})))
}
pub async fn embedded(
    contract: Contract,
    opt: &Options,
    correct: bool,
    progress: Option<std::sync::Arc<AtomicU32>>,
) -> Result<Report> {
    ensure!(
        opt.authorized_local.is_none() && contract.method == "POST",
        "only embedded POST fixtures"
    );
    let router = match (contract.path.as_str(), correct) {
        ("/tickets", true) => Router::new().route("/tickets", post(correct_ticket)),
        ("/tickets", false) => demo::router(),
        ("/ranges", true) => ranges::router(),
        ("/ranges", false) => Router::new().route("/ranges", post(faulty_interval)),
        _ => anyhow::bail!("select /tickets or /ranges"),
    };
    runner::execute(
        contract,
        opt,
        router,
        if correct {
            "embedded correct control"
        } else {
            "embedded lab demo (simulated defects)"
        },
        progress,
    )
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub spec: String,
    pub strategy: Strategy,
    pub seed: u32,
    pub cases: u32,
    pub rate: u32,
    pub concurrency: u32,
    pub correct: bool,
    pub extended: bool,
    pub pairs: bool,
}
impl Config {
    pub fn prepare(&self) -> Result<(Contract, Options)> {
        ensure!(
            self.spec.len() <= 65536
                && (1..=500).contains(&self.cases)
                && (1..=100).contains(&self.rate)
                && (1..=8).contains(&self.concurrency),
            "out of bounds"
        );
        let c = parse(&self.spec)?;
        ensure!(
            c.method == "POST" && matches!(c.path.as_str(), "/tickets" | "/ranges"),
            "only embedded POST /tickets or /ranges"
        );
        let mut opt = Options::try_parse_from(["lab"])?;
        opt.strategy = self.strategy;
        opt.seed = self.seed.into();
        opt.cases = self.cases;
        opt.rate = self.rate;
        opt.concurrency = self.concurrency;
        opt.extended = self.extended;
        opt.pairs = self.pairs;
        Ok((c, opt))
    }
}
#[derive(Serialize)]
pub struct Trial {
    path: String,
    strategy: Strategy,
    seed: u64,
    budget: u32,
    defects: usize,
    detected: BTreeSet<&'static str>,
    observations: u32,
    false_positives: u32,
    false_negatives: usize,
    detection_rate: f64,
    field_coverage: f64,
    mutation_coverage: f64,
    elapsed_ms: f64,
    control_ms: f64,
    first: Option<u32>,
}
const STRATEGIES: [Strategy; 3] = [Strategy::Random, Strategy::Boundary, Strategy::Ontology];
pub const SEEDS: [u64; 7] = [11, 23, 37, 41, 53, 71, 89];
pub const BUDGET: u32 = 12;
fn score(report: &Report, control: &Report, elapsed_ms: f64, control_ms: f64) -> Result<Trial> {
    ensure!(
        report.errors + control.errors == 0,
        "execution error invalidates pair"
    );
    let mut detected = BTreeSet::new();
    let mut first = None;
    let mut false_positives = control.faults;
    for (o, c) in report.observations.iter().zip(&control.observations) {
        ensure!(
            o.mutation_id == c.mutation_id && o.sampled == c.sampled,
            "unpaired input"
        );
        if o.outcome == "pass" {
            continue;
        }
        // Locked fixtures have disjoint signatures for their seeded departures.
        let has = |field: &str, rule: &str| {
            o.request_violations
                .iter()
                .any(|v| v.field == field && v.rule == rule)
        };
        let id = match (report.path.as_str(), o.outcome, o.rule) {
            ("/tickets", "server_error", _) if has("count", "maximum") => "T-high",
            ("/tickets", "invalid_response", _)
                if has("name", "maxLength")
                    && o.response_violations
                        .iter()
                        .any(|v| v.field == "ok" && v.rule == "type") =>
            {
                "T-long"
            }
            ("/tickets", "accepted_invalid", _) if has("name", "minLength") => "T-empty",
            ("/ranges", "accepted_invalid", "additionalProperties")
                if has("", "additionalProperties") =>
            {
                "R-extra"
            }
            ("/ranges", "accepted_invalid", _) if has("start", "x-less-than") => "R-equal",
            _ => {
                false_positives += 1;
                continue;
            }
        };
        first.get_or_insert(o.index);
        detected.insert(id);
    }
    let defects = if report.path == "/tickets" { 3 } else { 2 };
    let coverage = &report.coverage;
    Ok(Trial {
        path: report.path.clone(),
        strategy: report.strategy,
        seed: report.seed,
        budget: report.total,
        defects,
        observations: report.faults,
        false_positives,
        false_negatives: defects - detected.len(),
        detection_rate: detected.len() as f64 / defects as f64,
        field_coverage: coverage.fields.values().filter(|n| **n > 0).count() as f64
            / coverage.fields.len() as f64,
        mutation_coverage: coverage.mutation_hits.len() as f64
            / coverage.mutations_available as f64,
        detected,
        elapsed_ms,
        control_ms,
        first,
    })
}
fn stats(values: impl Iterator<Item = f64>) -> Value {
    let v: Vec<_> = values.collect();
    if v.is_empty() {
        return Value::Null;
    }
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
    json!({"mean":mean,"sd":sd,"n":v.len()})
}
fn summary(trials: &[Trial]) -> Vec<Value> {
    let mut rows = vec![];
    for path in ["/tickets", "/ranges"] {
        for strategy in STRATEGIES {
            let group: Vec<_> = trials
                .iter()
                .filter(|t| t.path == path && t.strategy == strategy)
                .collect();
            macro_rules! metric {
                ($key:ident) => {
                    stats(group.iter().map(|t| t.$key as f64))
                };
            }
            rows.push(json!({"path":path,"strategy":strategy,"detection_rate":metric!(detection_rate),
                "unique":stats(group.iter().map(|t|t.detected.len() as f64)),
                "observations":metric!(observations),"false_positives":metric!(false_positives),
                "false_negatives":metric!(false_negatives),"field_coverage":metric!(field_coverage),
                "mutation_coverage":metric!(mutation_coverage),"elapsed_ms":metric!(elapsed_ms),"control_ms":metric!(control_ms),
                "first":stats(group.iter().filter_map(|t|t.first.map(f64::from)))}));
        }
    }
    rows
}
pub async fn experiment() -> Result<(Value, String)> {
    let mut trials = Vec::new();
    let mut csv = String::from(
        "path,strategy,seed,budget,defects,detected,unique,observations,false_positives,false_negatives,detection_rate,field_coverage,mutation_coverage,elapsed_ms,control_ms,first\n",
    );
    for spec in [include_str!("../demo.yaml"), include_str!("../ranges.yaml")] {
        for (i, seed) in SEEDS.into_iter().enumerate() {
            for offset in 0..3 {
                let mut opt = Options::try_parse_from(["experiment", "--extended", "--pairs"])?;
                opt.cases = BUDGET;
                opt.seed = seed;
                opt.rate = 200;
                opt.concurrency = 1;
                opt.strategy = STRATEGIES[(i + offset) % 3];
                let run = async |correct| -> Result<_> {
                    let c = parse(spec)?;
                    let start = Instant::now();
                    let r = embedded(c, &opt, correct, None).await?;
                    Ok((r, start.elapsed().as_secs_f64() * 1000.))
                };
                let (control, baseline) = run(true).await?;
                let (faulty, ms) = run(false).await?;
                let t = score(&faulty, &control, ms, baseline)?;
                use std::fmt::Write;
                writeln!(
                    csv,
                    "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    t.path,
                    json!(t.strategy).as_str().unwrap(),
                    seed,
                    BUDGET,
                    t.defects,
                    t.detected.iter().copied().collect::<Vec<_>>().join("|"),
                    t.detected.len(),
                    t.observations,
                    t.false_positives,
                    t.false_negatives,
                    t.detection_rate,
                    t.field_coverage,
                    t.mutation_coverage,
                    t.elapsed_ms,
                    t.control_ms,
                    t.first.map(|v| v.to_string()).unwrap_or_default()
                )?;
                trials.push(t);
            }
        }
    }
    Ok((
        json!({"budget":BUDGET,"seeds":SEEDS,"summary":summary(&trials),"trials":trials}),
        csv,
    ))
}
