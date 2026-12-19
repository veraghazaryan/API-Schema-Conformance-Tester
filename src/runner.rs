use crate::{
    demo,
    ontology::{Contract, Strategy, Violation, seeded},
};
use anyhow::Result;
use clap::Parser;
use rand::Rng;
use rand::seq::SliceRandom;
use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, path::PathBuf, time::Duration};
use tokio::{
    net::TcpListener,
    task::JoinSet,
    time::{Instant, sleep_until},
};

#[derive(Parser, Debug)]
#[command(about = "API Schema Conformance Tester for authorized local APIs")]
pub struct Options {
    #[arg(long, value_enum, default_value = "ontology")]
    pub strategy: Strategy,
    /// Local OpenAPI 3.0 contract (defaults to embedded demo.yaml)
    #[arg(long)]
    pub spec: Option<PathBuf>,
    #[arg(long, default_value_t = 42)]
    pub seed: u64,
    /// Include valid boundaries, optional omissions and non-null type mismatches
    #[arg(long)]
    pub extended: bool,
    /// Add up to eight adjacent two-field mutations per round
    #[arg(long)]
    pub pairs: bool,
    /// Authorize testing the supplied spec on exactly 127.0.0.1:PORT
    #[arg(long, requires = "spec")]
    pub authorized_local: Option<std::net::SocketAddrV4>,
    /// Export the selected model as a new JSON file and exit without sending requests
    #[arg(long,conflicts_with_all=["json","authorized_local"])]
    pub export_model: Option<PathBuf>,
    /// Total requests across shuffled rounds
    #[arg(long,default_value_t=9,value_parser=clap::value_parser!(u32).range(1..=10000))]
    pub cases: u32,
    #[arg(long,default_value_t=4,value_parser=clap::value_parser!(u32).range(1..=32))]
    pub concurrency: u32,
    /// Maximum launches per second
    #[arg(long,default_value_t=50,value_parser=clap::value_parser!(u32).range(1..=200))]
    pub rate: u32,
    #[arg(long,default_value_t=2000,value_parser=clap::value_parser!(u64).range(1..=30000))]
    pub timeout_ms: u64,
    /// Write JSON alongside the console summary
    #[arg(long)]
    pub json: Option<PathBuf>,
    /// Exit 1 on contract violations
    #[arg(long)]
    pub fail_on_fault: bool,
}
#[derive(Serialize, Debug, PartialEq)]
pub struct Observation {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sampled: Option<Value>,
    pub mutation_id: usize,
    pub fields: Vec<String>,
    pub index: u32,
    pub field: String,
    pub rule: &'static str,
    pub request_violations: Vec<Violation>,
    pub response_violations: Vec<Violation>,
    pub accepted_invalid: bool,
    pub expected: u16,
    pub status: Option<u16>,
    pub outcome: &'static str,
}
#[derive(Serialize, Debug, PartialEq)]
pub struct Coverage {
    pub fields: BTreeMap<String, u32>,
    pub mutation_hits: BTreeMap<usize, u32>,
    pub mutations_available: usize,
}
#[derive(Serialize, Debug, PartialEq)]
pub struct Report {
    pub method: &'static str,
    pub strategy: Strategy,
    pub passed: u32,
    pub accepted_invalid_count: u32,
    pub response_constraint_failures: BTreeMap<String, BTreeMap<&'static str, u32>>,
    pub coverage: Coverage,
    pub path: String,
    pub pairs: bool,
    pub seed: u64,
    pub fixture: String,
    pub extended: bool,
    pub round_size: usize,
    pub errors: u32,
    pub total: u32,
    pub faults: u32,
    pub outcomes: BTreeMap<&'static str, u32>,
    pub groups: BTreeMap<String, u32>,
    pub observations: Vec<Observation>,
}
impl Report {
    pub fn summary(&self) -> String {
        let mut s = format!(
            "{} {} | seed {} | {} requests | {} faults\n",
            self.method, self.path, self.seed, self.total, self.faults
        );
        s.push_str(&format!(
            "  {} | {:?} | {} {} | {} execution errors\n",
            self.fixture,
            self.strategy,
            if self.strategy == Strategy::Random {
                "templates"
            } else {
                "round size"
            },
            self.round_size,
            self.errors
        ));
        s.push_str(&format!(
            "  {} passed | fields {}/{} | mutations {}/{} (attempted)\n",
            self.passed,
            self.coverage.fields.values().filter(|n| **n > 0).count(),
            self.coverage.fields.len(),
            self.coverage.mutation_hits.len(),
            self.coverage.mutations_available
        ));
        if self.faults > 0 {
            s.push_str("  Contract violations by primary outcome\n");
            for (outcome, description) in [
                (
                    "accepted_invalid",
                    "invalid input received a conforming 200",
                ),
                (
                    "invalid_response",
                    "200 had invalid content type, JSON or schema",
                ),
                ("server_error", "service returned 5xx"),
                ("rejected_valid", "valid input received 422"),
                ("unexpected_status", "status outside the declared responses"),
            ] {
                if let Some(count) = self.outcomes.get(outcome) {
                    s.push_str(&format!("    {count} x {description}\n"));
                }
            }
        }
        if self.accepted_invalid_count > 0 {
            s.push_str(&format!(
                "  Invalid requests receiving 200 (all outcomes): {}\n",
                self.accepted_invalid_count
            ));
        }
        if !self.response_constraint_failures.is_empty() {
            s.push_str("  Response schema violations by field and constraint\n");
            for (field, rules) in &self.response_constraint_failures {
                let name = if field.is_empty() { "(object)" } else { field };
                for (rule, count) in rules {
                    s.push_str(&format!("    {count} x {name} / {rule}\n"));
                }
            }
        }
        if !self.groups.is_empty() {
            s.push_str("  Non-passing requests by field / mutation / outcome\n");
        }
        for (key, n) in &self.groups {
            s.push_str(&format!("  {n} x {key}\n"));
        }
        s
    }
}
async fn success_body(mut response: reqwest::Response) -> Result<Value, &'static str> {
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport_outcome)? {
        if data.len() + chunk.len() > 65536 {
            return Err("response_limit");
        }
        data.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&data).map_err(|_| "invalid_response")
}
fn transport_outcome(e: reqwest::Error) -> &'static str {
    if e.is_timeout() {
        "timeout"
    } else {
        "transport_error"
    }
}
fn classify(expected: u16, status: u16, valid_body: bool) -> &'static str {
    match status {
        500..=599 => "server_error",
        200 if !valid_body => "invalid_response",
        200 if expected != 200 => "accepted_invalid",
        422 if expected != 422 => "rejected_valid",
        n if n == expected => "pass",
        _ => "unexpected_status",
    }
}
pub async fn run(contract: Contract, opt: &Options) -> Result<Report> {
    anyhow::ensure!(
        opt.authorized_local.is_some()
            || (contract.path == "/tickets" && contract.method == "POST"),
        "other paths require --authorized-local"
    );
    run_with_router(contract, opt, demo::router()).await
}
async fn run_with_router(
    contract: Contract,
    opt: &Options,
    router: axum::Router,
) -> Result<Report> {
    execute(
        contract,
        opt,
        router,
        "embedded ticket demo (simulated defects)",
        None,
    )
    .await
}
pub(crate) async fn execute(
    contract: Contract,
    opt: &Options,
    router: axum::Router,
    label: &str,
    progress: Option<std::sync::Arc<std::sync::atomic::AtomicU32>>,
) -> Result<Report> {
    anyhow::ensure!(
        (1..=32).contains(&opt.concurrency)
            && (1..=200).contains(&opt.rate)
            && (1..=10000).contains(&opt.cases)
            && (1..=30000).contains(&opt.timeout_ms),
        "invalid worker bounds"
    );
    let mut service = JoinSet::new();
    let (addr, fixture) = if let Some(addr) = opt.authorized_local {
        anyhow::ensure!(
            *addr.ip() == std::net::Ipv4Addr::LOCALHOST && addr.port() != 0 && opt.spec.is_some(),
            "authorization requires --spec and 127.0.0.1 with a nonzero port"
        );
        (addr.into(), format!("authorized local service {addr}"))
    } else {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let addr = listener.local_addr()?;
        service.spawn(async move { axum::serve(listener, router).await });
        (addr, label.to_string())
    };
    let url = format!("http://{addr}{}", contract.path);
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_millis(opt.timeout_ms))
        .build()?;

    let mut jobs = JoinSet::new();
    let mut observations = Vec::new();
    let mut rng = seeded(opt.seed);
    let cases = contract.select(opt.strategy, opt.extended, opt.pairs).rules;
    let round_size = cases.len();
    let mut pending = Vec::new();
    let mut coverage = Coverage {
        fields: contract
            .request
            .field_names()
            .map(|name| (name.clone(), 0))
            .collect(),
        mutation_hits: BTreeMap::new(),
        mutations_available: round_size - 1,
    };
    let response = std::sync::Arc::new(contract.response);
    let gap = Duration::from_nanos(1_000_000_000u64.div_ceil(opt.rate.into()));
    let mut next = Instant::now();
    for index in 1..=opt.cases {
        if jobs.len() >= opt.concurrency as usize {
            observations.push(jobs.join_next().await.unwrap()?);
        }
        let mutation_id = if opt.strategy == Strategy::Random {
            rng.random_range(1..round_size)
        } else {
            if pending.is_empty() {
                pending.extend(0..round_size);
                pending.shuffle(&mut rng);
            }
            pending.pop().unwrap()
        };
        let selected = &cases[mutation_id];
        let mut case = selected.case.clone();
        let sampled = if opt.strategy == Strategy::Random {
            contract.request.draw(&mut case, &mut rng);
            Some(case.body[&case.field].clone())
        } else {
            None
        };
        if mutation_id != 0 {
            *coverage.mutation_hits.entry(mutation_id).or_default() += 1;
        }
        for field in &case.fields {
            *coverage.fields.get_mut(field).unwrap() += 1;
        }
        let fields = case.fields.clone();
        let field = case.field.clone();
        let rule = case.rule;
        let request_violations = if sampled.is_some() {
            contract.request.violations(&case.body)
        } else {
            selected.violations.clone()
        };
        let expected = if request_violations.is_empty() {
            200
        } else {
            422
        };
        let request = client
            .request(contract.method.parse()?, &url)
            .json(&case.body);
        let schema = response.clone();
        sleep_until(next).await;
        next = Instant::now() + gap;
        let completed = progress.clone();
        jobs.spawn(async move {
            let mut response_violations = vec![];
            let (status, outcome) = match request.send().await {
                Ok(r) => {
                    let code = r.status().as_u16();
                    let json_type = r
                        .headers()
                        .get(reqwest::header::CONTENT_TYPE)
                        .and_then(|h| h.to_str().ok())
                        .and_then(|s| s.split(';').next())
                        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"));
                    let outcome = if code == 200 && !json_type {
                        "invalid_response"
                    } else if code == 200 {
                        match success_body(r).await {
                            Ok(body) => {
                                response_violations = schema.violations(&body);
                                classify(expected, code, response_violations.is_empty())
                            }
                            Err(reason) => reason,
                        }
                    } else {
                        classify(expected, code, false)
                    };
                    (Some(code), outcome)
                }
                Err(e) => (None, transport_outcome(e)),
            };
            if let Some(p) = completed {
                p.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            Observation {
                sampled,
                index,
                mutation_id,
                fields,
                field,
                rule,
                accepted_invalid: expected == 422 && status == Some(200),
                request_violations,
                response_violations,
                expected,
                status,
                outcome,
            }
        });
    }
    while let Some(job) = jobs.join_next().await {
        observations.push(job?);
    }
    observations.sort_by_key(|o| o.index);
    let mut groups = BTreeMap::new();
    let mut outcomes = BTreeMap::new();
    let mut errors = 0;
    let mut faults = 0;
    let mut response_constraint_failures = BTreeMap::new();
    let mut accepted_invalid_count = 0;
    for o in &observations {
        accepted_invalid_count += u32::from(o.accepted_invalid);
        for violation in &o.response_violations {
            let rules = response_constraint_failures
                .entry(violation.field.clone())
                .or_insert_with(BTreeMap::new);
            *rules.entry(violation.rule).or_default() += 1;
        }
        *outcomes.entry(o.outcome).or_default() += 1;
        if o.outcome != "pass" {
            if matches!(o.outcome, "timeout" | "transport_error" | "response_limit") {
                errors += 1;
            } else {
                faults += 1;
            }
            let label = if o.field.is_empty() {
                "(object)"
            } else {
                &o.field
            };
            *groups
                .entry(format!("{} / {} / {}", label, o.rule, o.outcome))
                .or_default() += 1;
        }
    }
    Ok(Report {
        method: contract.method,
        strategy: opt.strategy,
        passed: opt.cases - errors - faults,
        accepted_invalid_count,
        response_constraint_failures,
        fixture,
        path: contract.path,
        pairs: opt.pairs,
        coverage,
        extended: opt.extended,
        round_size,
        errors,
        seed: opt.seed,
        total: opt.cases,
        faults,
        groups,
        outcomes,
        observations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn statuses() {
        assert_eq!(classify(200, 422, false), "rejected_valid");
        assert_eq!(classify(422, 422, false), "pass");
        assert_eq!(classify(422, 404, false), "unexpected_status");
        assert_eq!(classify(422, 503, false), "server_error");
    }

    #[tokio::test]
    async fn delayed_demo_respects_budget_and_concurrency() {
        use axum::{
            extract::Request,
            middleware::{Next, from_fn},
        };
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering::SeqCst},
        };
        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let measured = peak.clone();
        let router = demo::router().layer(from_fn(move |req: Request, next: Next| {
            let active = active.clone();
            let peak = measured.clone();
            async move {
                peak.fetch_max(active.fetch_add(1, SeqCst) + 1, SeqCst);
                tokio::time::sleep(Duration::from_millis(60)).await;
                active.fetch_sub(1, SeqCst);
                next.run(req).await
            }
        }));
        let contract = || crate::ontology::parse(include_str!("../demo.yaml")).unwrap();
        let mut opt = Options::parse_from([
            "test",
            "--cases",
            "5",
            "--concurrency",
            "2",
            "--rate",
            "200",
        ]);
        let report = run_with_router(contract(), &opt, router.clone())
            .await
            .unwrap();
        assert_eq!(report.observations.len(), 5);
        assert_eq!(report.errors, 0);
        assert!((1..=2).contains(&peak.load(SeqCst)));
        opt.timeout_ms = 5;
        opt.cases = 1;
        let report = run_with_router(contract(), &opt, router).await.unwrap();
        assert_eq!((report.errors, report.faults), (1, 0));
        assert_eq!(report.observations[0].outcome, "timeout");
    }

    #[tokio::test]
    async fn put_reaches_only_the_embedded_test_route() {
        // Exercise method dispatch without authorizing a separate service.
        let contract = crate::ontology::parse(include_str!("../profile.yaml")).unwrap();
        let router = demo::router().route(
            "/profiles",
            axum::routing::put(|| async { axum::Json(serde_json::json!({"ok":true})) }),
        );
        let opt = Options::parse_from(["test", "--cases", "3", "--strategy", "boundary"]);
        assert!(
            super::run(
                crate::ontology::parse(include_str!("../profile.yaml")).unwrap(),
                &opt
            )
            .await
            .is_err()
        );
        let report = run_with_router(contract, &opt, router).await.unwrap();
        assert_eq!(report.method, "PUT");
        assert!(report.observations.iter().all(|o| o.status == Some(200)));
    }

    #[tokio::test]
    async fn response_limit_is_an_execution_error() {
        let router = demo::router().layer(axum::middleware::map_response(
            |_: axum::response::Response| async { axum::Json("a".repeat(65536)) },
        ));
        let opt = Options::parse_from(["test", "--cases", "1"]);
        let contract = crate::ontology::parse(include_str!("../demo.yaml")).unwrap();
        let report = run_with_router(contract, &opt, router).await.unwrap();
        assert_eq!((report.errors, report.faults), (1, 0));
        assert_eq!(report.observations[0].outcome, "response_limit");
    }
}
