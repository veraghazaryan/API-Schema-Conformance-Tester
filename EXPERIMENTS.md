# Comparing three conformance strategies

## Research question

At a fixed cost of twelve requests, how often does each strategy reveal a planted defect in two small input-validation tasks? The response variable is the fraction of distinct planted defects detected within a trial. Secondary outcomes include the number of fault observations, coverage, execution time and first detection. Results describe this finite set of seeds and fixtures.

## Replication

From the repository root, use a fresh output directory.

```sh
cargo run --locked --bin experiment -- target/my-trials
```

The executable starts and stops embedded toy services. It needs loopback permission and accepts no service address. Files use create-new semantics. Open `results.json` under **Experiments** in the dashboard. The [reference JSON](experiments/reference/results.json) contains all trials, detected IDs and grouped measurements. The [CSV](experiments/reference/trials.csv) contains one row per pair. IDs within a cell use a vertical bar. Blank first-detection cells indicate no detection.

The run uses the locked debug build, one worker, a limit of 200 launches/s, and 2 s per request. Timings include planning, listener and client setup, pacing, HTTP and aggregation. Parsing precedes the timer. Runs are sequential. For each contract and seed, the strategy order rotates by one position per seed. A matched correct control precedes each defective run. Both receive the same twelve requests. The scorer checks mutation IDs and randomly drawn values for agreement. Any execution error invalidates the experiment. There is no early stopping after detection.

The two contracts are [demo.yaml](demo.yaml) and [ranges.yaml](ranges.yaml). Seven seeds (11, 23, 37, 41, 53, 71, 89), three strategies and two contracts yield 42 paired trials, 84 runs and 1,008 requests. Comparisons are paired by contract, seed and budget. The strategies consume random draws differently, so an equal seed does not imply identical bodies across strategies.

## Ground truth

The handlers are handwritten independently of schema parsing and generation. The ticket control checks both types, count 1–5 and name length 1–8. The interval control checks exactly two integer keys with 0 ≤ start < end ≤ 10. The controlled variants deliberately deviate as follows.

| ID | Trigger with other fields valid | Observable departure |
|---|---|---|
| T-high | count above five | 500 instead of 422 |
| T-empty | empty name | 200 instead of 422 |
| T-long | name longer than eight | 200 with a string in the Boolean ok field |
| R-equal | equal in-range endpoints | 200 with width one instead of 422 |
| R-extra | extra key on valid interval | 200 instead of 422 |

The defective ticket handler checks types, then count, then name. The interval handler clamps a zero width to one so its response passes structural validation. T-long counts once despite simultaneously accepting invalid input and returning malformed success. The mapping belongs only to these five disjoint fixture signatures. The scorer uses operation, primary verdict and request violation, plus response type evidence for T-long. For R-equal the fixture rejects strictly inverted endpoints. These assumptions do not support general root-cause attribution. The tester never receives a defect ID from a service. The controls are correct for the supplied contracts. Importing a changed contract can invalidate that assumption.

## Operational definitions

- Random selects a top-level property uniformly with replacement and samples a type-compatible value from a bounded domain. Other fields retain examples. It does not remove properties or introduce new keys.
- Boundary shuffles the valid control, legal endpoints and adjacent outside values. It uses scalar boundaries, including Boolean alternatives, without order or closed-object operators.
- Ontology uses the extended paired plan with omission, type, boundary, closed-object, order and simultaneous mutations when selected. The twelve-request budget truncates both ontology plans. Boundary repeats part of its nine-case plan. Random has no round requirement.
- Unique detections count the set of matched IDs per trial. Detection rate divides by three for tickets and two for intervals. False negatives count undetected IDs, including defects whose triggers were never generated. False positives count fault observations on correct controls plus any unassigned faulty-run alarms. These are different units, so they should not be combined into a classification confusion matrix.
- Attempt coverage counts distinct targeted top-level fields and distinct non-control operator IDs over each strategy's own plan. A random operator can draw many values. Complete operator coverage is easy for small plans and says little about shared input-space coverage.
- First detection is a one-based request index. A mean over detecting runs excludes censored trials. Each cell reports mean and population standard deviation over the specified seeds, with no inferential significance claim.

## Reference measurements

| Contract | Strategy | Detection % | Mean distinct | Mean fault observations | Mean missed | Plan coverage % | First detection (n) | Mean ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Tickets | Random | 33.3 ± 17.8 | 1.00 | 2.14 | 2.00 | 100 | 5.33 (6) | 74.61 |
| Tickets | Boundary | 100 ± 0 | 3.00 | 4.00 | 0 | 100 | 2.00 (7) | 75.60 |
| Tickets | Ontology | 85.7 ± 16.5 | 2.57 | 2.57 | 0.43 | 75.2 | 3.57 (7) | 74.29 |
| Intervals | Random | 21.4 ± 24.7 | 0.43 | 0.57 | 1.57 | 100 | 4.67 (3) | 75.33 |
| Intervals | Boundary | 0 ± 0 | 0 | 0 | 2 | 100 | — (0) | 73.26 |
| Intervals | Ontology | 71.4 ± 36.4 | 1.43 | 1.43 | 0.57 | 61.9 | 2.67 (6) | 74.70 |

All trials targeted both fields. No false positives were recorded. The JSON supplies standard deviations and sample sizes for each metric including control times. The first archived run used the disjoint outcome signatures. A replay with explicit field-evidence checks reproduced all non-timing fields in every row and aggregate.

The ticket defects are directly reachable through scalar boundaries. The larger ontology plan sometimes spends its budget elsewhere. For intervals, scalar endpoint changes around the supplied examples cannot yield equality or add an extra property. Random draws sometimes attain equality. The ontology plan selects both triggers but may miss them within twelve requests. This interaction with fixture design prevents a universal ranking.

Only two small stateless services, five designed defects, one budget and seven fixed seeds were evaluated. The schema is also the source of the oracle, so correlated modeling errors remain possible. Timing differences include scheduler noise and enforced pacing. No throughput, production reliability or generalization claim follows.
