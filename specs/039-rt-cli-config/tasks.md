# Tasks: 039 `rt:cli` and `rt:config`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/cli/tests/`: startup failure tests with missing and invalid settings, exit code 78; fail first (FR-002)
- [ ] T002 [US2] CLI parsing and help snapshots, and plain output of prompts, progress and styles without a terminal and with `NO_COLOR`; fail first (FR-005, FR-006)

## Phase 2: the modules
- [ ] T003 [US2] `std/cli/`: `cli.command`, `cli.run`, `cli.parse`, `cli.help`, `cli.completions`, `prompt.text`, `prompt.password`, `prompt.confirm`, `prompt.select`, `progress.bar`, `ProgressBar.prototype.update`, `ProgressBar.prototype.finish`, `progress.spinner`, `Spinner.prototype.stop` (FR-001, FR-005, FR-006)
- [ ] T004 [US2] `std/cli/`: `style`, `supportsColor`, `args`, `exit` (FR-001, FR-005, FR-006)
- [ ] T005 [US1] `std/config/`: `defineConfig`, `config`, `loadConfig`, `onConfigReload`, `env.get`, `env.require`, `env.all` (FR-001, FR-002, FR-003, FR-004)
- [ ] T006 M4, once 054 exists: `std/config/load.ts`: loading before core start, wired with 054 (FR-002)
- [ ] T007 `std/config/mod.ts`: secret masking in logs and errors (FR-003)
- [ ] T008 reload on `SIGHUP` across cores (FR-004)

## Phase 3: closing
- [ ] T009 `docs/tracking.md`: startup cost measurement and prose check of messages (SC-002, SC-003)
- [ ] T010 `docs/tracking.md`: coverage at 95 % (SC-001)
