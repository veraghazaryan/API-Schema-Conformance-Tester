# Independent review of the original baseline

For the subsequent local-service phase see [final results](TEST_RESULTS.md). The review below records the earlier implementation and its limits.

The five acceptance criteria in [PROJECT.md](PROJECT.md) define the scope. All HTTP traffic used the embedded service. [Local results](TEST_RESULTS.md) include the exact commands and counts.

## Requirements and findings

| Criterion | Review and evidence |
|---|---|
| Equivalent JSON/YAML and unsupported constraints | The format test compares parsed contracts. The old extractor accepted arbitrary version suffixes, duplicate required names and ignored constraints outside the selected schemas. The parser now checks the numeric patch, required body, media types, response declarations and unsupported parameters and security. It normalizes required order and supports omission. See [profile](ONTOLOGY.md) for compatibility restrictions. |
| Seeded full round with control | The original nine cases cover the demo rules but null was the only type probe and there were no dedicated valid endpoints. Extended generation adds those endpoints, non-null mismatches, optional omissions and boolean false. Unit tests check precise witnesses including i32 extremes, Unicode and a zero minimum length. |
| Embedded destination and bounded execution | Reviewed ephemeral IPv4 loopback binding, disabled proxies and redirects, bounded JoinSet, launch spacing and request timeout. The delayed demo test checks a five-request partial run with at most two simultaneous handlers and separately induces a timeout. CLI replay checks aggregate elapsed time and equality at concurrency one and four. |
| Distinct outcomes and repeat counts | Malformed success masked invalid acceptance in the primary label. The independent flag now retains both facts without double counting. Body read failures are separated from invalid JSON and execution errors from contract faults. A changed-contract test checks valid rejection and malformed success independently. |
| Reports, exits and CI | Both formats and exits 0, 1 and 2 were exercised locally. The workflow runs locked checks and tests on pushes and pull requests. Added a job deadline, explicit demo seed and missing-artifact failure. Unix input protection now catches hard links that canonical paths missed. |

## What the knowledge model proves

The typed contract stores two objects, named fields, required membership, types, example values and intervals. These relationships support both generation and validation across different contracts. Validation now yields ordered field/rule evidence. The runner derives expectations from that evidence without consulting the service. This is a small executable domain model with hand-coded predicate semantics. It has no general inference engine. Generation and validation share definitions, so correlated mistakes remain possible. The altered-contract test supplies independent expected verdicts.

The demo deliberately accepts empty names, returns a string for long names and sends HTTP 500 above count five. The runner observes statuses and response values. It never infers a crash or assigns a cause from a status. Changing the schema can create additional disagreements even with identical service code. Counts measure affected requests, not independent bugs.

## Verification and remaining limits

Formatting, compilation and Clippy with warnings denied passed. All 8 unit and 5 integration tests passed. Seed 71 produced 12 passes and 6 faults in 18 requests. Strict extended seed 42 produced 12 passes and 3 faults in 15 requests. Both recorded zero execution errors.

- This is a trusted local profile reader. It does not validate the full document or support references, nested schemas, additional response codes or 422 bodies. The 200/422 convention can misclassify APIs with different semantics. Unknown properties are allowed. The YAML dependency is deprecated.
- Single-field probes miss interactions and interior values. A partial budget may miss a rule. Replay depends on the same contract, mode and locked build. The report omits a contract fingerprint and timing can change outcomes.
- Launch spacing measures scheduling. A timed-out handler can outlive the client request. No total wall-clock budget or input file size cap is enforced. Transport interruption was not independently induced. File alias checks assume stable paths.
- Remote Actions and artifact upload remain unverified. Stable Rust and runner images can change. No deployment is required by the classroom criteria. The workspace was untracked at review time, so CI requires committing the files.
