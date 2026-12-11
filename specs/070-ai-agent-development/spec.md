# Specification 070: Development with AI agents

**Branch**: `070-ai-agent-development` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M5 · **Source**: the owner's request of 11-12-2026 to make rt ready for application development with AI coding agents; decisions D-055.

## Summary

rt is new, so coding agents write what they have seen most: Node, Express, React, Next.js and npm. The strict types,
the diagnostics with rewrites and the batteries-included library help them recover, at the cost of iterations. 064 gives
agents an MCP server, 062 documentation for models, 040 agent instructions in every project and 016 diagnostics for
habits of other frameworks. This specification adds the rest: a migration command from Next.js, Express and Remix,
agent skills for the common tasks, and an evaluation corpus with a runner that measures how agents do on real tasks, so
that diagnostics, documentation and skills improve from data.

## User stories

### Story 1: an agent builds a feature in rt (P1)

As a developer who works with a coding agent, I want it to add a paginated CRUD with validation to my rt project and leave it compiling, tested and secure.

Independent test: `cargo xtask agent-eval` with the reference agent on the corpus; success rate and iterations recorded per task.

Acceptance scenarios:

1. Given the task `crud-with-pagination` and the project's `AGENTS.md`, skills and `rt mcp`, when the agent works, then the checks of the task pass: build, tests, security corpus, boundaries.

### Story 2: move an existing application (P2)

As a team with a Next.js application, I want `rt migrate` to convert what it can and list what remains.

Independent test: migrate three open-source sample applications of each framework; every converted file compiles, and every remaining part has a diagnostic and a report line.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-agents.md` exists with its behaviour.
- **FR-002**: `rt migrate` converts the constructs of the contract, never produces code that fails to compile without a `habit::` diagnostic at the place, and writes a report with converted and remaining parts per file.
- **FR-003**: Skills follow the `SKILL.md` format with a description that tells the agent when to use them, and each skill's steps are checked by a test that runs them on a starting project.
- **FR-004**: The evaluation corpus has at least 40 tasks across the areas of the standard library, the UI, server functions, data, security and migration, each with automatic checks.
- **FR-005**: `cargo xtask agent-eval` runs any agent given as a command, isolates every run in a fresh copy without network except the model provider the agent uses, and records the metrics of the contract; running it against a hosted model is an action that needs the owner's yes for that use, as the common rules require.
- **FR-006**: Each toolchain release records an evaluation run with the reference agent, and a release does not lower the success rate of the previous one by more than 5 points without its cause written in `docs/tracking.md`.

### Success criteria

- **SC-001**: The reference agent succeeds in at least 80 % of the corpus tasks with at most 5 `rt check` iterations per task on average when 064, 062, 040 and 016 are complete.
- **SC-002**: `rt migrate` converts at least 70 % of the lines of the sample applications to compiling rt code.
- **SC-003**: Every skill's steps pass their test.

## Edge cases

- An agent that loops on a diagnostic: the runner stops a run after 30 minutes or 50 iterations and records it as failed with the last diagnostics.
- A migrated project that uses a package with no rt equivalent: the report lists it with the closest `rt:*` module or the FFI route.
