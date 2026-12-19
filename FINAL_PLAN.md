# Independent audit and acceptance plan

## Baseline findings

Reviewed the source, fixtures, CLI tests, manifests, workflow, offline UI and project notes. The CLI already has explicit loopback authorization, bounded workers, deterministic shuffles and a separate interval fixture. Its typed model has no stable constraint references. Only POST, flat properties, inclusive intervals and a single order relation are executable. Unselected operations can be overlooked. Examples and repeated mutations are constant. The ticket handler has three intentional hardcoded departures from its contract. The single primary verdict and grouped observation counts cannot establish independent defect counts. No matched correct ticket control, experimental protocol, or statistical comparison exists. The dashboard relies on separately supplied files and cannot supervise runs. The original review describes earlier milestones, including restrictions since lifted. No evidence establishes hosted CI success.

## Acceptance criteria set before implementation

1. Preserve all existing tests, default ticket plan and CLI exit behavior. Run fmt, check, strict all-target Clippy and the complete locked suite.
2. Export operation, typed schemas, predicates and links from mutation IDs to constraints. Demonstrate tracing to observation indices and distinguish expected evidence from observed HTTP results.
3. Exercise three deterministic strategies. Verify sampled values change across requests and seeds. Test bounded enums, integer constraints, array and object validation, and an additional method. Reject unsupported combinations. Preserve all worker bounds and authorization.
4. Compare the strategies on matched correct and defective embedded services using at least five paired seeds per contract and equal request budgets. Save per-trial JSON and CSV, timing, coverage, first detection, unique defect counts, false positives and misses, and aggregate variability. Do not infer defect identity outside the fixture protocol.
5. Launch an optional loopback app with a single Cargo command. Verify imported spec, run, progress, cancellation, history, model navigation and comparison display. Accept no destination, path or shell argument from the browser. Keep file mode and CLI independent.
6. Document reproduction, limitations and actual local checks separately from planned checks. No hosted CI or full OpenAPI claims.

## Acceptance record

The [final verification record](TEST_RESULTS.md) covers items 1, 3 and 5. The [model vocabulary](ONTOLOGY.md), predicate selector and research tests cover item 2. The [experimental protocol](EXPERIMENTS.md) and reference JSON and CSV cover item 4. The [launch guide](README.md) and limitations in each document cover item 6. Hosted CI remains unverified.
