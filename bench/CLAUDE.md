# CLAUDE.md — bench/

The root `CLAUDE.md` applies here in full. This folder holds the performance scenarios of rt (057): the TechEmpower
tests, latency under constant load, startup time, executable size, memory per in-flight request and the development
cycle, with the same application written for rt, Node, Bun and Rust with axum.

- Measurements run on an idle machine with pinned cores, warm-up discarded and at least three rounds with their spread.
  Results go to `bench/results/<date>-<scenario>.json` with the machine, the kernel and the versions.
- The comparison applications use the same database schema and the same machine. They are measurement tools and never
  part of the product; their npm or cargo dependencies stay inside `bench/apps/`.
- Lowering a target, dropping a case or trimming a corpus to pass is forbidden.
