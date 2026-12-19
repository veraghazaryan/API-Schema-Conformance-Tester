# Research build verification

Local Linux, Rust and Cargo 1.100.1. The checks below apply to the research build. Historical results follow for comparison.

| Check | Observed result |
|---|---|
| cargo fmt --check, cargo check, cargo clippy --all-targets -- -D warnings | All passed |
| cargo build --locked --bins | All binaries compiled |
| cargo test --locked | 14 library, 7 CLI and 6 research tests passed, no failures |
| node dashboard/verify.mjs --lab | Offline and local Chrome checks passed |
| cargo run --locked --bin experiment -- experiments/reference | 42 paired trials, 1,008 toy HTTP requests |
| cargo run --locked --bin experiment -- target/research-replay | Repeated 42 pairs, identical non-timing trial and group data |

The Rust tests cover PUT dispatch on an embedded test route, the extended schema profile, invalid inputs, matched controls, fixed boundary plans, random generation replay across concurrency settings, changed seeds and archived trial consistency. Existing CLI tests retained strict and non-strict exit checks. A separate seed 71 run recorded 12 passes, six faulty observations and zero errors. Both trial CSV files were reconciled row by row against their JSON. The [protocol](EXPERIMENTS.md) includes the measured means, variation and scope.

Chrome checked imported data, filtering, file export, model mismatch, phone-width overflow, a PUT model and its predicate selector. The local app check rejected a missing API header and an unexpected target field. It verified progress and cancellation, loaded ranges.yaml, detected two planted faults in 19 requests, traversed the model trace, completed a random control run, restored history and rendered six comparison bars.

The tests use temporary loopback listeners. No external service was tested. Hosted CI, other browsers, sustained maximum load, recovery from process failure and standalone interval process startup were not verified. The original dashboard and earlier suite counts below describe previous builds.

## Local verification before the research extension

Linux with rustc and Cargo 1.100.1. HTTP tests used only embedded toy routes for tickets and intervals on temporary IPv4 loopback ports.

| Command | Observed result |
|---|---|
| cargo fmt --check | Passed |
| cargo check | Passed |
| cargo clippy --all-targets -- -D warnings | Passed |
| cargo test --locked | 13 unit and 7 integration tests passed, 0 failed |
| demo_replay with embedded demo.yaml, seed 71 and 18 cases | Exit 0, 12 passes, 6 faults, 0 errors |
| cargo run --locked -- --spec ranges.yaml --extended --pairs --export-model target/interval-model-final.json | Exit 0, 19 selected rules including control |

## End-to-end evidence

The ticket demo exercised 2/2 fields and 8/8 mutation IDs. Two empty names were accepted, two long names produced malformed successes and two high counts produced simulated 500 responses. The report counted four invalid inputs receiving 200 and two response type failures on ok. The replay test compared the JSON at concurrency one and four and checked aggregate launch spacing.

The independent CLI test embedded the standalone interval handler alongside the ticket handler and explicitly authorized the temporary listener. It compared the exported plan with observations from 38 extended paired requests. Both fields were targeted 20 times each. All 18 mutation IDs were attempted twice. Every observed status matched the model. The closed-object, strict order and simultaneous type cases were included.

| CLI scenario | Observed exit |
|---|---:|
| Strict interval run, 38 passes, zero faults or errors | 0 |
| Strict interval run with deliberately incompatible response constraint and changed example | 1 |
| Strict interval run with a directory as report destination after one request | 2 |
| Strict embedded run with six faulty observations | 1 |
| Invalid arguments or missing authorization for /ranges | 2 |

Unit tests also exercised a delayed embedded route, the task cap, timeout accounting, a success body over 64 KiB, the pair cap, equal and inverted intervals, unsupported references and literal path restrictions. The CLI rejects non-loopback addresses before sending requests.

The sandbox initially denied socket creation. The full suite passed with loopback permission. The standalone binary compiled, but its separate process startup, remote CI and artifact upload were not exercised. No other local service was contacted. Transport interruption and sustained maximum-budget operation were not independently measured. The acceptance evidence applies to the documented profile and these fixtures.

## Original offline dashboard

The local Chrome smoke check passed with the generated seed 71 ticket report and matching model. It verified the four overview totals, server-error filtering, model request inspection, a byte-identical report download, rejection of a model in the report input, and the unavailable coverage state for an older report. The independent interval model remained unlinked and displayed the equality rule. Both tabs fit the page width at 375 CSS pixels. Other browsers and physical mobile devices were not tested.

Formatting, cargo check, Clippy with warnings denied and all 20 Rust tests passed again. The dashboard changes no CLI arguments, JSON schemas or CI configuration.
