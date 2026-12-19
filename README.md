# API Schema Conformance Tester

This Rust CLI derives bounded JSON requests from a small OpenAPI 3.0 profile. It predicts 200 or 422 from the contract and checks observed statuses and success bodies. Use synthetic data and disposable local services you have permission to test. POST and PUT can modify data.

## Launch the local application

```sh
cargo run --locked --bin app
```

Open the printed loopback URL. Stop the server with Ctrl-C. The initial view is a labeled recording. For a live demonstration, open **Test lab**, choose **Intervals**, keep **Ontology-driven**, **Extended** and **Pairs** enabled, enter **19** requests, then select **Run tests**. Inspect the two planted faults and follow **Trace through model**. Repeat with the correct control to see all 19 pass. The last five completed browser runs are available in the lab until reload. Export a report to retain it.

Import a trusted OpenAPI file of up to 64 KiB to compare a modified POST /tickets or /ranges contract against the corresponding embedded implementation. The browser cannot choose a network destination. Use the offline model export for other paths or PUT. See the [dashboard guide](dashboard/README.md) for limits and browser verification.

## Reproduce the comparison

```sh
cargo run --locked --bin experiment -- target/my-trials
```

Choose a fresh directory. This evaluates three strategies against correct and defective embedded implementations using seven paired seeds. **Experiments** displays the archived measurements in the local app and can load your generated results.json. The [protocol and results](EXPERIMENTS.md) define the five defects and explain why strategy rankings change between contracts. See also the [audit and acceptance plan](FINAL_PLAN.md).

## Embedded demonstration

With current stable Rust and Cargo, run these commands from the project root.

```sh
cargo build --locked
cargo run --locked -- --spec demo.yaml --seed 71 --cases 18 --json target/report.json
cargo run --locked -- --extended --cases 15 --fail-on-fault
```

The first run exercises two nine-request rounds against the embedded ticket service. Expect six faulty observations. The extended run exercises one round and deliberately exits 1. The service simulates empty-name acceptance, a malformed success and a 500. No separate server is needed.

## Independent local API

Start the included stateless interval service in a separate terminal.

```sh
cargo run --locked --bin ranges
```

It prints its temporary address. In another terminal replace PORT below with the printed port. Stop the service with Ctrl-C afterward.

```sh
cargo run --locked -- --spec ranges.yaml --authorized-local 127.0.0.1:PORT --extended --pairs --cases 19 --fail-on-fault --json target/ranges.json
```

The API independently checks that 0 ≤ start < end ≤ 10 and returns the width. Expect 19 passes, including rejection of equal endpoints. For another explicitly authorized local API, supply its own [supported contract](ONTOLOGY.md) and exact address. The flag asserts permission for that run. The tester accepts only literal 127.0.0.1 and a nonzero port. It ignores server URLs, disables proxies and redirects, and never discovers services. Without the flag only the embedded /tickets operation runs.

## Inspect the model offline

```sh
cargo run --locked -- --spec ranges.yaml --extended --pairs --export-model target/ranges-model.json
```

To inspect the new PUT profile with bounded arrays, enums, exclusive integer endpoints and nested properties, run the following offline command.

```sh
cargo run --locked -- --spec profile.yaml --extended --pairs --export-model target/profile-model.json
```

Choose a fresh filename. Export creates a new JSON file without starting a service or sending HTTP. It includes example bodies. Match its rule IDs to a report generated with the same contract, build and mode. Count the rules to choose a complete round budget for fixed plans. Random testing samples with replacement.

| Option | Default | Meaning |
|---|---|---|
| --strategy | ontology | ontology, boundary or random. Extended and pair flags affect ontology only |
| --spec | embedded demo.yaml | Trusted local YAML or JSON up to 1 MiB |
| --authorized-local | absent | Explicit loopback address, requires --spec |
| --extended | off | Additional type, optional and endpoint cases |
| --pairs | off | Up to eight adjacent two-field cases per round |
| --export-model | absent | Offline export, incompatible with --json and --authorized-local |
| --cases | 9 | 1–10000 requests total, may stop mid-round |
| --seed | 42 | Unsigned 64-bit generation and ordering seed |
| --concurrency | 4 | 1–32 outstanding worker tasks |
| --rate | 50 | 1–200 task launches per second |
| --timeout-ms | 2000 | 1–30000 ms per HTTP request |
| --json | absent | Replace a dedicated output file in an existing directory |
| --fail-on-fault | off | Enable strict exit status |

## Reading reports

The console shows the strategy, fixture, operation, seed, round size, passes, faults, errors and attempted coverage. JSON adds ordered observations, primary outcome totals and non-pass groups. Each observation contains the targeted fields, mutation ID, expected and actual statuses, request and response violations and primary outcome. A malformed 200 takes priority over accepted invalid input. The independent accepted_invalid flag preserves both facts. The JSON report includes `passed`, `accepted_invalid_count` and `response_constraint_failures`. The last map counts failures by response field and constraint. The empty key denotes the whole object. These counts can overlap primary outcomes. For example, the 18-request demo has four invalid requests receiving 200, including two with malformed success bodies. Empty response violations can also mean no schema check took place.

Coverage counts attempts including execution errors. Fields count targets, including both members of a pair. Mutation hits count distinct plan IDs and their repetitions, excluding control ID zero. Coverage describes the selected plan and cannot establish exhaustive validation.

Exit 0 means execution completed, including non-strict runs with faults. Strict runs with faults exit 1. Invalid input, setup or output failures, timeouts, transport errors and the 64 KiB success-body limit exit 2 with priority over faults.

## Verification

```sh
cargo fmt --check
cargo check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

Tests require loopback socket permission. CI embeds both handlers in the toy server for HTTP tests and checks both fixtures and strict exit codes and is configured to upload the ticket report and interval model. See [architecture](ARCHITECTURE.md), [defense](DEFENSE.md), [local results](TEST_RESULTS.md), [original criteria](PROJECT.md) and [review](REVIEW.md).

## Optional offline dashboard

Open [dashboard/index.html](dashboard/index.html) directly in a modern browser. Keep the dashboard directory together. No server, build step, or package installation is required. The initial demonstration uses a recorded embedded ticket run with simulated defects.

Use **Import JSON** to load a report from `--json` and optionally a matching ontology from `--export-model`. Select **Inspect** to compare expected and observed statuses. **Knowledge model** shows constraints and rule selection. **Export report** downloads the complete active report, including filtered-out observations. See the [dashboard guide](dashboard/README.md) for examples, limitations and browser checks.

Direct file mode has no test execution interface. The local application runs only the embedded fixtures. Separately authorized services remain a CLI feature.
