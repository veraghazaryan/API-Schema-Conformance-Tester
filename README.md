<div align="center">

<img src=".github/axiom-banner.svg" alt="AXIOM — Contract Intelligence. A contract is a promise. Does it hold?" width="100%">

# API Schema Conformance Tester

**An experimental platform for turning API contracts into explainable tests.**

[![Live showcase](https://img.shields.io/badge/EXPLORE-LIVE_SHOWCASE-7358d9?style=for-the-badge)](https://veraghazaryan.github.io/API-Schema-Conformance-Tester/)
[![Run locally](https://img.shields.io/badge/RUN-AXIOM_LAB-147f83?style=for-the-badge)](#run-axiom-locally)
[![Research](https://img.shields.io/badge/READ-RESEARCH-34466a?style=for-the-badge)](#the-experiment)

[![Rust](https://img.shields.io/badge/Rust-2024-292d3e?logo=rust&logoColor=white)](Cargo.toml)
[![OpenAPI](https://img.shields.io/badge/OpenAPI-3.0_subset-6ba539?logo=openapiinitiative&logoColor=white)](ONTOLOGY.md)
[![Project](https://img.shields.io/badge/UFAR-Project_S3_2026--27-54418c)](#the-team)

[**Open the interactive website ↗**](https://veraghazaryan.github.io/API-Schema-Conformance-Tester/)

</div>

---

## 01 / The idea

An API contract describes what a service promises to accept and return. But documentation alone cannot guarantee that an implementation follows those promises.

**AXIOM asks a simple question: what happens when we deliberately break a rule?**

Instead of relying solely on handwritten examples, AXIOM builds a typed knowledge model from a supported OpenAPI contract, generates bounded requests, predicts their expected outcomes and compares those predictions with observed HTTP responses. Each result can be traced back to the constraint being tested.

> **From a specification to a test. From a test to evidence. From evidence to an explanation.**

## 02 / Explore the project

| Interactive website | Local research laboratory |
| :--- | :--- |
| Explore the project without installing anything. | Execute the actual Rust testing engine. |
| Choose contracts and strategies in a browser simulation. | Run controlled HTTP experiments against embedded fixtures. |
| Navigate the knowledge graph and view archived research results. | Inspect faults, coverage, run history and export reports. |
| [**Launch the showcase ↗**](https://veraghazaryan.github.io/API-Schema-Conformance-Tester/) | [**Local setup ↘**](#run-axiom-locally) |

The public website is an illustrative JavaScript simulation, not a hosted Rust backend. Real HTTP measurements are produced by the local application and experiment runner.

## 03 / How AXIOM thinks

```mermaid
flowchart LR
    A["OpenAPI contract"] --> B["Typed knowledge model"]
    B --> C["Seeded test generation"]
    C --> D["Controlled HTTP service"]
    B --> E["Expected outcome"]
    D --> F["Observed outcome"]
    E --> G["Conformance verdict"]
    F --> G
    G --> H["Report and rule trace"]
```

Imagine an interval API whose contract requires `0 ≤ start < end ≤ 10`.

```json
{ "start": 0, "end": 0 }
```

| Contract rule | Prediction | Defective fixture | Verdict |
| :--- | :---: | :---: | :--- |
| Start must be strictly less than end | HTTP 422 | HTTP 200 | Accepted invalid input |

AXIOM identifies the disagreement and associates it with the relevant constraint. It can also detect malformed success responses and unexpected server statuses.

## 04 / What we built

| Capability | Description |
| :--- | :--- |
| **Contract interpretation** | Supported OpenAPI 3.0 YAML/JSON profiles, typed objects and selected validation constraints. |
| **Three generation strategies** | Random, boundary-value and ontology-driven testing with reproducible seeds. |
| **Explainable results** | Expected vs. observed statuses, response validation, targeted fields and rule IDs. |
| **Interactive research lab** | Configuration, run and stop controls, ontology navigation, fault inspection and coverage charts. |
| **Experimental framework** | Paired correct and deliberately defective implementations with JSON and CSV measurements. |
| **Offline analysis** | Model export, report import and a standalone browser dashboard. |

## 05 / The experiment

We investigated how three testing strategies perform under the same twelve-request budget on two small API contracts.

<div align="center">

| Paired trials | HTTP requests | Strategies | Planted defects |
| :---: | :---: | :---: | :---: |
| **42** | **1,008** | **3** | **5** |

</div>

**Mean percentage of distinct planted defects detected** across seven seeds:

| Strategy | Tickets | Intervals |
| :--- | ---: | ---: |
| Random | 33.3% | 21.4% |
| Boundary | **100%** | 0% |
| Ontology-driven | 85.7% | **71.4%** |

Boundary testing excelled when defects were triggered by scalar limits. Ontology-driven testing performed better on the interval fixture, which included relational and closed-object constraints. No false positives were recorded in these trials.

**The takeaway:** the structure of the contract matters. No strategy won universally.

These results concern only the two controlled fixtures, five designed defects, seven seeds and one request budget; they are not a general production reliability benchmark.

[Experimental protocol and full results](EXPERIMENTS.md) · [Reference data (JSON)](experiments/reference/results.json) · [Trial data (CSV)](experiments/reference/trials.csv)

## 06 / Run AXIOM locally

Requirements: stable Rust and Cargo, and loopback socket permission.

```bash
git clone https://github.com/veraghazaryan/API-Schema-Conformance-Tester.git
cd API-Schema-Conformance-Tester
cargo run --locked --bin app
```

Open the local URL printed in the terminal. In **Test lab**, select **Intervals**, choose **Ontology-driven** with **Extended** and **Pairs** enabled, set the budget to **19** requests, then run the tests. Inspect the two planted defects and repeat with the correct control.

To reproduce the research comparison in a fresh output directory:

```bash
cargo run --locked --bin experiment -- target/my-trials
```

To verify the code:

```bash
cargo fmt --check
cargo check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

AXIOM is a bounded educational research tool, not a general-purpose API scanner. The browser lab uses controlled embedded implementations; explicitly authorized loopback services can be tested using the CLI. Use disposable services and synthetic data. POST and PUT requests may modify data.

[**Complete setup and CLI usage guide →**](USAGE.md)

## 07 / Project documentation

| Explore | Reference |
| :--- | :--- |
| Installation, CLI options, reports and examples | [Usage guide](USAGE.md) |
| System architecture and execution flow | [Architecture](ARCHITECTURE.md) |
| Supported contracts and knowledge model | [Ontology](ONTOLOGY.md) |
| Experimental methodology and limitations | [Experiments](EXPERIMENTS.md) |
| Local and offline dashboard | [Dashboard guide](dashboard/README.md) |
| Verification and acceptance | [Test results](TEST_RESULTS.md) · [Acceptance plan](FINAL_PLAN.md) |
| Academic project and defense | [Project criteria](PROJECT.md) · [Defense](DEFENSE.md) · [Review](REVIEW.md) |

## 08 / The team

**French University in Armenia (UFAR)**  
Faculty of Computer Science and Applied Mathematics · Professional Project S3 · 2026–2027

| Name | Role |
| :--- | :--- |
| [Vera Ghazaryan](https://github.com/veraghazaryan) | Project team member |
| [Yeva Dallakyan](https://github.com/yevaoa) | Project team member |
| Robert Tadevosyan | Project mentor |

---

<div align="center">

**AXIOM / CONTRACT INTELLIGENCE**

*Because an API should do what it promises.*

[Explore the project website ↗](https://veraghazaryan.github.io/API-Schema-Conformance-Tester/)

</div>
