# API Schema Conformance Tester
Build a reproducible classroom experiment using a disposable toy HTTP service. Parse a flat OpenAPI contract, derive single-field validation cases, schedule bounded runs and compare observations with the contract.

## Acceptance criteria
- Equivalent YAML and JSON produce identical rules. Reject unsupported constraints.
- A complete seeded round exercises every rule and a valid control.
- Only the embedded service receives requests. Bound parallelism, start rate, duration per request and total count.
- Identify accepted invalid input, malformed success and simulated server failure separately. Repeat rounds aggregate counts.
- Exercise both report formats and CI exit codes. Pass formatting, checking, linting and tests.
