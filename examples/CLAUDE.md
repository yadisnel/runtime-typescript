# CLAUDE.md — examples/

The root `CLAUDE.md` applies here in full. This folder holds the example applications that serve as exit criteria of
the milestones (065): `hello` (M0), `rest-api` (M2), `fullstack` with login, CRUD and real time (M3), `modules-200` for
the development cycle (057) and `techempower` for the benchmarks.

- Each example is a normal rt project (`rt.toml`, `src/`, `tests/`) built with the `rt` of this repository, with no
  dependency outside `rt:*` unless the example exists to show dependencies.
- Each example has its tests and runs in `e2e/`.
