# Tasks: 017 Debugging and stack traces

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: story 1, debuggers (P1)

- [ ] T001 [US1] `e2e/tests/debugger.rs`: scripted `gdb` and `lldb` sessions; fail first (FR-001, FR-002, SC-001)
- [x] T002 [US1] `crates/rtc-codegen-harness/tests/dwarf.rs` first, then `crates/rtc-codegen-common/src/dwarf.rs`: line tables, type descriptions and the places of the variables that the IR names (FR-001, FR-002)
- [x] T003 [US1] `crates/rtc-codegen-common/src/names.rs` and `dwarf.rs`: symbol naming of functions and closures; the resume functions take the name of their function when 009 makes them (FR-003)
- [ ] T004 [US1] `toolchain/debug/rt_gdb.py`, `rt_lldb.py` and the `.debug_gdb_scripts` section (`crates/rtc-codegen-harness/tests/stripped.rs`), checked by the sessions of T001 (FR-002)
- [x] T005 [US1] `crates/rt-cli/tests/debug.rs`, then `crates/rt-cli/src/cmd/debug.rs`: the command `rt debug` (FR-008)

## Phase 2: line table and dumps

- [x] T006 `crates/rtc-codegen-common/src/rt_lines.rs` and `crates/rt-abi/src/symbolize.rs` with round-trip tests (FR-004)
- [ ] T007 `crates/rt-abi/tests/program_frames.rs`: a panic and a stall show the calls of the program; then the wiring of errors, panics, stall detector and `RT_BACKTRACE` to the symbolizer (FR-005)
- [ ] T008 `crates/rt-runtime/tests/sigquit.rs`: the dump lists every core and every in-flight request with its age and the process keeps serving; fail first; then `crates/rt-runtime/src/sigquit.rs` (FR-007)

## Phase 3: story 2, profiles (P1)

- [ ] T009 [US2] `e2e/tests/frame_pointers.rs`: frame pointer check in both back ends (FR-006)
- [ ] T010 [US2] `perf` attribution measurement on `examples/rest-api` (SC-002)
- [ ] T011 `.rt_lines` size on `examples/fullstack`; coverage of the touched modules at 95 % (SC-003)

## Phase 4: variables and inlined calls (story 1)

- [x] T012 [US1] the `.ir` files of `crates/rtc-tests/lower`, then `crates/rtc-lower/src/locals.rs`: the variables of the source in the IR, with those a closure captures (FR-002)
- [x] T013 [US1] `crates/rtc-codegen-common/src/dwarf/inlined.rs`: the inlined calls, once 009 T024 inlines them in the IR (FR-001)
