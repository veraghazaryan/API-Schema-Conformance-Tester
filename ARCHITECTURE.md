# Architecture

```mermaid
flowchart LR
  Spec[Local contract] --> Model[Typed objects and selected rules]
  Model --> Export[Offline JSON export]
  Model --> Worker[Seeded bounded worker]
  Worker -->|default| Ticket[Embedded ticket service]
  Worker -->|explicit authorization| Local[Separate loopback API]
  Ticket --> Judge[Status and success body checks]
  Local --> Judge
  Model --> Judge
  Judge --> Report[Ordered observations and coverage]
```

- **main.rs** reads a trusted contract up to 1 MiB, selects offline export or HTTP execution, writes reports and maps results to exit codes. Model export uses create-new semantics. Reports replace the selected file after checking for aliases to the spec, including hard links on Unix.
- **ontology.rs** resolves one level of local object references, checks constraints, selects concrete mutations and derives expected outcomes. The same typed model feeds export and execution. Neither service participates in inference.
- **demo.rs** implements the intentionally faulty embedded service. **src/bin/ranges.rs** is a separate executable with handwritten rules and no tester imports. Both bind temporary 127.0.0.1 ports. The standalone binary and the integration harness share the independent router in **src/bin/ranges/handler.rs**. The harness mounts it alongside the embedded ticket route on a temporary listener and passes that exact address to the CLI.
- **runner.rs** validates limits and selects the destination. Embedded mode requires /tickets. Separately running services require an explicit IPv4 loopback address and a supplied contract. Literal path validation prevents URL components from changing the destination. The client ignores proxies and redirects.

One producer shuffles indices into the finite plan. It waits for a task slot and launch deadline before spawning each job. Each deadline is relative to the actual launch to avoid catch-up bursts. Reqwest bounds request duration. Successful JSON reads stop above 65,536 bytes. The client bounds outstanding jobs, not work a service continues after cancellation. There is no global wall-clock deadline.

The worker records attempted fields and mutation IDs, drains jobs, then sorts observations by launch index. Ordered maps aggregate primary outcomes and non-pass groups. Each request contributes at most one fault or execution error. A separate aggregation counts invalid requests receiving 200 and groups response violations by field and constraint, preserving overlapping evidence. Storage grows with the finite plan and request budget. Sorting costs O(n log n). The seed controls order. Network timing and service state can still vary.

## Research application

The CLI, app and experiment binaries share the same contract parser, strategy selection, request scheduling and status classifier. The producer draws random values before spawning tasks and recalculates the expectation. A completion counter advances after each HTTP job. Plans and reports carry the HTTP method and strategy.

- **src/lab.rs** defines the two additional toy variants, bounded browser configuration, paired trial protocol, signature attribution and summary statistics. The standalone interval handler and original ticket handler remain independent of the schema interpreter. The scorer runs after inference and transport.
- **src/bin/experiment.rs** writes fresh JSON and CSV files. It runs both variants on ephemeral loopback listeners, rotating the order of the three strategies across seeds.
- **src/bin/app.rs** binds a temporary IPv4 loopback port. Static assets, two sample contracts and the reference comparison are compiled into the executable. The server exposes fixed routes. A run accepts typed JSON and a contract string. Unknown fields, out-of-range settings, unsupported methods and unknown fixtures are rejected. The browser supplies no host, port, filesystem path or executable. The interface checks Host, requires a custom API header and checks Origin for POST. No CORS permission is granted. These checks do not authenticate other local processes. Use a trusted single-user environment.
- A single job owns a task handle and atomic completion counter. Stopping aborts the parent, dropping worker and fixture task sets. A completion can publish only if it still owns the active counter. The server retains the latest result in memory. The browser keeps five completed runs per tab. No durable database or partial report is created on cancellation.
- **dashboard/lab.js** connects only on the loopback HTTP origin. File mode keeps JSON import, graph navigation, coverage, inspection, experimental file comparison and export without starting the server. The browser never launches a process.

The same schema can produce different verdicts when paired with different implementations. A custom contract only changes the oracle and generator. It cannot install a new handler. Offline analysis of PUT and other supported routes remains possible.
