# Offline dashboard

Open `dashboard/index.html` in a browser, including directly from disk. Keep the adjacent JavaScript and CSS files in place. Direct file mode needs no web server or installed dependencies. Reloading restores the bundled demo. Imported content stays in memory. Treat downloaded reports and model examples as potentially sensitive.

## Example files

From the repository root, generate these files with the Rust CLI. Use fresh output names for model exports. The report command replaces its output.

```sh
cargo run --locked -- --seed 71 --cases 18 --json target/dashboard-demo.json
cargo run --locked -- --export-model target/dashboard-model.json
cargo run --locked -- --spec ranges.yaml --extended --pairs --export-model target/interval-model-final.json
```

The first two commands reproduce the demo data embedded in `demo.js`, with JSON whitespace compacted. The third illustrates a different contract with a strict ordering relationship. It runs offline.

- **Overview** starts with faults selected when present. Choose all requests to include passes. Filter by outcome or search for a field, mutation, HTTP status or request number. Results use pages of 25.
- **Coverage** counts attempted targets, including execution errors. Expand each chart for hit counts. The control is excluded from mutation coverage. Reports without coverage show unavailable charts.
- **Inspect** shows recorded request and response violations, expected and actual statuses and the original observation. A missing status displays a dash. Empty response evidence does not prove a valid body. The CLI omits raw bodies and headers.
- **Import JSON** accepts a CLI report and/or a version 1 model up to 32 MiB each. Loading a report clears any previous model. Loading only an ontology keeps the current report. The viewer checks structure and report totals but cannot authenticate files.
- **Knowledge model** shows property constraints, relationships and the path from a mutation target to a predicted status. Try rule 17 in the extended paired interval model. The inspector displays a planned request only when path, modes, plan size and observed rule evidence agree. Reports contain no contract digest. Confirm both files came from the same contract and build. A different model remains independently browsable.
- **Export report** saves the full original JSON text from the active report. Importing an ontology alone leaves the report unchanged. Use the CLI for testing and model generation.

## Optional browser smoke check

With Node.js 22 and Google Chrome on Linux, generate the three example files above, then run `node dashboard/verify.mjs` from the project root. This development check launches headless Chrome with a temporary profile and a debugging pipe. It downloads the report into that temporary directory. It also checks an older report without coverage when available at `target/extended.json`. Neither Node nor Chrome automation is required by the viewer or the Rust CI workflow.

## Optional Rust application

Run `cargo run --locked --bin app` from the repository root, open its printed URL and select **Test lab**. The application is designed for one trusted local user and a single active tab. The initial ticket data remains a recorded demonstration. Live runs use the embedded service indicated by the operation path. An imported file replaces the selected preset after loading. The corresponding implementation remains fixed.

| Control | Limits |
|---|---|
| Contract | Trusted YAML or JSON up to 64 KiB, POST /tickets or /ranges |
| Implementation | Correct control or seeded defects |
| Strategy | Ontology, boundary, random |
| Configuration | 1–500 requests, unsigned 32-bit seed, 1–100 launches/s, 1–8 workers |
| Fixed bounds | 2 s HTTP timeout, 64 KiB success response, one active run |

**Stop** cancels the active run and discards partial results. Closing the dialog does not cancel a job. Reopen the lab to see progress or the last five completed runs in this tab. Click a history entry and choose **Export report** for a permanent copy. Closing the app with Ctrl-C stops its listener. Use the CLI to export a matching ontology with the same strategy and flags. The static file viewer also accepts PUT models. The model browser shows links for each predicate and up to 25 observed attempts for a selected ID. Use **Overview** for the complete paginated list.

**Experiments** loads the project's measured reference in app mode. Either mode accepts an experiment results.json file up to 1 MiB. The graphs display grouped summaries from the file. Generate new measurements with the [experiment binary](../EXPERIMENTS.md). Importing measurements runs no tests.

For the additional live smoke checks, generate the three example files above plus the following model, then build the local app and run the verification script.

```sh
cargo run --locked -- --spec profile.yaml --extended --pairs --export-model target/final-profile-model.json
cargo build --locked --bin app
node dashboard/verify.mjs --lab
```

The optional Node script starts the compiled application and a temporary Chrome session, exercises the live toy routes and terminates both processes. The browser UI has no access to this script.
