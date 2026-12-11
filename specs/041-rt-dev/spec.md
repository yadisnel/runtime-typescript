# Specification 041: `rt dev`

**Branch**: `041-rt-dev` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: design document section 6.6 and the decision box of 6.6, chapter 14 (development cycle under 300 ms); decisions D-022.

## Summary

`rt dev` is the daily development loop. It compiles with Cranelift, which generates code in milliseconds, keeps every
module's result in the cache (018), and on each save recompiles only the affected modules, relinks, and restarts the
process handing the open listening sockets to the new one, so the browser never sees a closed connection. Island state
in the browser survives through hot replacement of the client JavaScript. There is no interpreter: the code tested in
development has the semantics of the production executable.

## User stories

### Story 1: save and see (P1)

As a developer, I want my change visible in under 300 ms after saving, with no refused connection.

Independent test: the `dev-cycle` scenario of 057 on `examples/modules-200`; a load of 100 requests per second during 50 reloads has zero connection errors.

Acceptance scenarios:

1. Given a running `rt dev`, when a route file is saved, then the new response is served within 300 ms and no request fails during the switch.

### Story 2: errors in the browser (P1)

As a developer, I want a compile error shown over my page with the code frame, and the page restored when I fix it.

Independent test: break and fix a file; the overlay appears and disappears.

### Story 3: island state kept (P2)

As a developer of a form, I want editing an island's code to keep what I typed.

Independent test: an island with a counter at 5; an edit of its markup keeps 5.

## Requirements

### Functional requirements

- **FR-001**: `rt dev` and its endpoints follow `contracts/api-rt-dev.md`.
- **FR-002**: File watching uses inotify with recursive watches and a 10 ms debounce; changes to `rt.toml` restart the whole build.
- **FR-003**: Each rebuild uses the incremental pipeline of 018 and the link skipping and full relink of 013 FR-009.
- **FR-004**: The new process takes the listeners through `SCM_RIGHTS` (D-022), runs startup (054), reports ready, then the old process stops accepting and drains in-flight requests within 5 s.
- **FR-005**: A build failure keeps the old process serving and sends the diagnostics to the terminal and the overlay.
- **FR-006**: Island modules changed without a server change are replaced in the browser keeping signal values whose name and type did not change; otherwise the page reloads.
- **FR-007**: CSS changes replace the stylesheet without reload.
- **FR-008**: Assets are served from disk without optimization in development (045 FR-012).
- **FR-009**: Migrations added under `migrations/` run on restart in development.
- **FR-010**: The development endpoints exist only in development builds.

### Success criteria

- **SC-001**: Save-to-served under 300 ms for a route body change on `examples/modules-200`.
- **SC-002**: Zero failed requests during 50 consecutive reloads under 100 requests per second.
- **SC-003**: Island state kept across markup edits in the HMR test.

## Edge cases

- A change that breaks the types of another module: diagnostics for both files, old process keeps serving.
- Two saves within 10 ms: one rebuild.
