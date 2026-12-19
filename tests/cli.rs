use serde_json::Value;
use std::{fs, process::Command};
fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_api-schema-tester"))
}

#[test]
fn demo_replay() {
    let file = format!("target/replay-{}.json", std::process::id());
    let mut previous = None;
    for (workers, strict) in [("1", false), ("4", true)] {
        let mut cmd = cli();
        cmd.args([
            "--seed",
            "71",
            "--cases",
            "18",
            "--json",
            &file,
            "--concurrency",
            workers,
        ]);
        if strict {
            cmd.arg("--fail-on-fault");
        }
        let start = std::time::Instant::now();
        let output = cmd.output().unwrap();
        assert_eq!(output.status.code(), Some(i32::from(strict)), "{output:?}");
        assert!(start.elapsed() >= std::time::Duration::from_millis(340));
        assert!(
            String::from_utf8(output.stdout)
                .unwrap()
                .contains("18 requests | 6 faults")
        );
        let report: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(report["observations"].as_array().unwrap().len(), 18);
        assert_eq!(report["passed"], 12);
        assert_eq!(report["accepted_invalid_count"], 4);
        assert_eq!(report["response_constraint_failures"]["ok"]["type"], 2);
        for key in [
            "name / minLength / accepted_invalid",
            "name / maxLength / invalid_response",
            "count / maximum / server_error",
        ] {
            assert_eq!(report["groups"][key], 2);
        }
        if let Some(old) = previous {
            assert_eq!(report, old);
        }
        previous = Some(report);
    }
    fs::remove_file(file).unwrap();
}
#[test]
fn rejects_bad_limits() {
    for args in [
        ["--cases", "0"],
        ["--rate", "201"],
        ["--timeout-ms", "0"],
        ["--concurrency", "33"],
    ] {
        assert_eq!(cli().args(args).output().unwrap().status.code(), Some(2));
    }
}

#[test]
fn protects_input() {
    let path = format!("target/contract-{}.yaml", std::process::id());
    let data = include_str!("../demo.yaml");
    fs::write(&path, data).unwrap();
    let output = cli()
        .args(["--spec", &path, "--json", &path])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("overwrite")
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), data);
    fs::remove_file(path).unwrap();
}

#[test]
fn extended_contract_changes_verdicts() {
    let path = format!("target/altered-{}.yaml", std::process::id());
    let file = format!("{path}.json");
    fs::write(
        &path,
        include_str!("../demo.yaml")
            .replace("maxLength: 8", "maxLength: 9")
            .replace("minimum: 1", "minimum: 0"),
    )
    .unwrap();
    let output = cli()
        .args([
            "--spec",
            &path,
            "--extended",
            "--cases",
            "15",
            "--json",
            &file,
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(report["round_size"], 15);
    assert_eq!(report["errors"], 0);
    let rows = report["observations"].as_array().unwrap();
    let row = |rule: &str| rows.iter().find(|o| o["rule"] == rule).unwrap();
    assert_eq!(row("atMinimum")["outcome"], "rejected_valid");
    assert_eq!(row("atMaxLength")["outcome"], "invalid_response");
    assert_eq!(row("atMaxLength")["accepted_invalid"], false);
    assert_eq!(row("maxLength")["accepted_invalid"], true);
    assert_eq!(row("maxLength")["response_violations"][0]["field"], "ok");
    assert_eq!(row("maximum")["request_violations"][0]["rule"], "maximum");
    fs::remove_file(path).unwrap();
    fs::remove_file(file).unwrap();
}

#[cfg(unix)]
#[test]
fn protects_hard_link() {
    let path = format!("target/link-{}.yaml", std::process::id());
    let output = format!("{path}.json");
    fs::write(&path, include_str!("../demo.yaml")).unwrap();
    fs::hard_link(&path, &output).unwrap();
    assert_eq!(
        cli()
            .args(["--spec", &path, "--json", &output])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        include_str!("../demo.yaml")
    );
    fs::remove_file(path).unwrap();
    fs::remove_file(output).unwrap();
}

#[test]
fn explicit_authorization_is_restricted() {
    for addr in [
        "localhost:8181",
        "127.0.0.1:0",
        "192.0.2.1:8080",
        "[::1]:8000",
        "http://127.0.0.1:1234",
    ] {
        let out = cli()
            .args(["--spec", "ranges.yaml", "--authorized-local", addr])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
    for args in [
        ["--authorized-local", "127.0.0.1:1234"],
        ["--spec", "ranges.yaml"],
    ] {
        assert_eq!(cli().args(args).output().unwrap().status.code(), Some(2));
    }
}

#[path = "../src/demo.rs"]
mod demo;
#[path = "../src/bin/ranges/handler.rs"]
mod ranges;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn independent_service_matches_export_and_strict_exits() {
    // Embed both toy routes in the test runtime. The CLI still needs explicit authorization.
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let server = tokio::spawn(async move {
        axum::serve(listener, demo::router().merge(ranges::router()))
            .await
            .unwrap()
    });
    assert!(addr.starts_with("127.0.0.1:"));
    let dir = std::env::temp_dir().join(format!("range-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let model = dir.join("model.json");
    let report = dir.join("report.json");
    let args = ["--spec", "ranges.yaml", "--extended", "--pairs"];
    let out = cli()
        .args(args)
        .arg("--export-model")
        .arg(&model)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let knowledge: Value = serde_json::from_slice(&fs::read(&model).unwrap()).unwrap();
    let rules = knowledge["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 19);
    assert_eq!(
        knowledge["contract"]["request"]["x-less-than"],
        serde_json::json!(["start", "end"])
    );
    let out = cli()
        .args(args)
        .args([
            "--authorized-local",
            &addr,
            "--cases",
            "38",
            "--fail-on-fault",
            "--json",
        ])
        .arg(&report)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let data: Value = serde_json::from_slice(&fs::read(&report).unwrap()).unwrap();
    assert_eq!(data["passed"], 38);
    assert_eq!(data["faults"], 0);
    assert_eq!(data["errors"], 0);
    assert_eq!(data["coverage"]["mutations_available"], 18);
    let hits = data["coverage"]["mutation_hits"].as_object().unwrap();
    assert_eq!(hits.len(), 18);
    assert!(hits.values().all(|v| v == 2));
    for name in ["start", "end"] {
        assert_eq!(data["coverage"]["fields"][name], 20);
    }
    for row in data["observations"].as_array().unwrap() {
        let rule = &rules[row["mutation_id"].as_u64().unwrap() as usize];
        assert_eq!(row["status"], rule["expected"]);
        assert_eq!(row["request_violations"], rule["violations"]);
        assert_eq!(row["fields"], rule["case"]["fields"]);
        if row["rule"] == "x-less-than" {
            assert_eq!(row["status"], 422);
            assert_eq!(row["request_violations"].as_array().unwrap().len(), 1);
        }
    }
    let altered = dir.join("altered.yaml");
    fs::write(
        &altered,
        include_str!("../ranges.yaml")
            .replace("maximum: 10, example: 4", "maximum: 4, example: 4")
            .replace(
                "end: {type: integer, minimum: 0, maximum: 10, example: 6}",
                "end: {type: integer, minimum: 0, maximum: 10, example: 7}",
            ),
    )
    .unwrap();
    let out = cli()
        .arg("--spec")
        .arg(&altered)
        .args([
            "--authorized-local",
            &addr,
            "--cases",
            "11",
            "--fail-on-fault",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .contains("invalid_response")
    );
    let out = cli()
        .args(args)
        .args([
            "--authorized-local",
            &addr,
            "--cases",
            "1",
            "--fail-on-fault",
            "--json",
        ])
        .arg(&dir)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .contains("1 requests")
    );
    for f in [model, report, altered] {
        fs::remove_file(f).unwrap();
    }
    fs::remove_dir(dir).unwrap();
    server.abort();
}
