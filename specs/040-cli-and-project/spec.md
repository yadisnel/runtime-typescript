# Specification 040: CLI and project

**Branch**: `040-cli-and-project` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 (`rt build`, `rt run`), M2 (the rest) (experimental modules: M5) · **Source**: agent-development review of 11-12-2026 (D-055); design document sections 6.1 and 6.2, section 11.3 (`rt.toml`); decisions D-001, D-009; design document section 12.2 (stability: new APIs enter `rtx:*` and move to `rt:*` when stable) and figure 11; principle V.

## Summary

`rt` is one command for everything: creating a project, checking it, building it, running scripts, and, through the
specifications that own them, developing, testing, benchmarking, managing dependencies, formatting, linting,
documenting and publishing. This specification owns the command-line frame (global options, output conventions, exit
codes, help), the project structure of section 6.2, the templates of `rt new`, the manifest `rt.toml` with its full
schema, the lock file `rt.lock`, and the commands `new`, `init`, `check`, `build`, `run`, `clean`, `doctor`, `info`,
`completions`, `help` and `--version`.


New standard library APIs enter as `rtx:*` modules, outside the stable core, and either become `rt:*` modules or
disappear. This specification fixes how experimental modules are enabled, marked, documented, stabilized and removed,
so that `rt:*` keeps its compatibility promise within each major version of the runtime.

## User stories

### Story 1: a new project in one command (P1)

As a developer new to rt, I want `rt new mi-app` to give me a project that builds, runs and passes its tests.

Independent test: `rt new` with each template, then `rt check`, `rt test` and `rt build` succeed and `rt dev` serves the example route.

Acceptance scenarios:

1. Given `rt new mi-app --template api`, when it finishes, then `mi-app/` has the structure of section 6.2 and `cd mi-app && rt build` produces `dist/mi-app`.

### Story 2: predictable commands (P1)

As a developer, I want every command to follow the same conventions for options, output and exit codes, so that scripts and CI can rely on them.

Independent test: the CLI conformance tests of `e2e/cli/` for every command.

### Story 3: a manifest that tells me what is wrong (P2)

As a developer, I want a misspelled key in `rt.toml` to be reported with the right key.

Independent test: manifest fixtures with typos, wrong types and unknown sections.

Acceptance scenarios:

1. Given `[server] prot = 8080`, then `rt check` reports `project::manifest` at that line with `did you mean "port"?`.

### Story 4: try a new API without risking the stable ones (P1)

As a developer, I want to opt into experimental modules knowingly.

Independent test: import an `rtx:` module without and with `[features] rtx = true`.

Acceptance scenarios:

1. Given no feature flag, when `rtx:example` is imported, then the build fails with `module::rtx-disabled` and the line to add.

## Requirements

### Functional requirements

- **FR-001**: Every command of `contracts/api-cli.md` exists with its options, output and exit codes; the commands owned by other specifications are listed there with their owner.
- **FR-002**: Global options for every command: `--quiet`, `--verbose`, `--color auto|always|never` (also `NO_COLOR`), `--offline`, `--locked`, `--frozen`, `--manifest-path`, `--jobs`, `-C <dir>`.
- **FR-003**: Exit codes: 0 success, 1 the operation failed (diagnostics, failing tests), 2 usage error, 3 environment error (missing tool, no permissions), 78 configuration error, 130 interrupted.
- **FR-004**: Human output goes to standard error with colours and progress; machine output (`--format json`, `--json`) to standard output, one JSON value per line.
- **FR-005**: `rt new` and `rt init` create the structure of section 6.2 with the files of `contracts/templates.md` for each template; generated projects pass `rt check`, `rt test` and `rt lint` with no finding.
- **FR-006**: `rt.toml` follows `contracts/manifest-schema.md`; unknown keys, wrong types and invalid values are `project::manifest` diagnostics with suggestions; the manifest is read once per command.
- **FR-007**: `rt.lock` follows its contract and is written only by the resolver (059).
- **FR-008**: `rt build` builds as 013 and 052 specify and prints the path, size, target and build time; `--explain` and `--emit` expose the compiler's decisions (008, 009, 012).
- **FR-009**: `rt run` compiles and runs a script with arguments, caching the build by content hash (018).
- **FR-010**: `rt doctor` checks the environment items of the contract and prints each result with the command that fixes it.
- **FR-011**: The CLI starts in under 20 ms for `rt --version` and loads the compiler lazily.
- **FR-012**: Every entry of `contracts/api-rtx.md` exists with its behaviour.
- **FR-013**: Experimental modules live under `std/rtx/` and ship with the toolchain; each has its README with the fields of the contract.
- **FR-014**: Stabilization follows the contract's criteria and is recorded in `docs/decisions.md` with the module, the version and the evidence.
- **FR-015**: Removal follows the contract and is announced one minor release before.
- **FR-016**: `rt:*` modules follow semantic versioning with the runtime; a deprecation lasts at least one major version (principle V).
- **FR-017**: `rt new` and `rt init` write agent instructions: `AGENTS.md` (read by most coding agents) and `CLAUDE.md` that points to it, with the strict-mode rules, the project conventions, the commands to check, test and run, the list of what does not exist in rt (npm, React, Node APIs) with the equivalent of each, and how to use the `rt mcp` tools; and a `.mcp.json` that registers `rt mcp`. `rt agents update` refreshes them when the toolchain changes.

### Success criteria

- **SC-001**: Every command has e2e tests of its options, output and exit codes.
- **SC-002**: A project created by each template passes `rt check`, `rt test`, `rt lint` and `rt build` on both targets.
- **SC-003**: Every manifest fixture produces its expected diagnostic.
- **SC-004**: `rt --version` under 20 ms.
- **SC-005**: A fixture experimental module goes through enable, warning, stabilization and old-path deprecation in tests.
- **SC-006**: `rt rtx list` output matches the toolchain contents.
- **SC-007**: A project created by `rt new` has `AGENTS.md`, `CLAUDE.md` and `.mcp.json`, and `rt agents update` rewrites them without touching lines the developer added outside the marked block.

## Edge cases

- `rt build` outside a project: exit 2 with `no rt.toml found in <dir> or its parents; run rt new`.
- Two `rt build` at once in one project: the second waits for the link lock (018 FR-005).
- Two experimental modules that depend on each other: allowed; a stable module may not import an experimental one (`module::stable-imports-rtx`).
