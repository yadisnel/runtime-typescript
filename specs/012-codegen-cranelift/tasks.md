# Tasks: 012 Cranelift code generation

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

## Phase 1: copied and imported code (D-046)

- [x] T001 `crates/rtc-cranelift`, `crates/rtc-cranelift-gen`, `crates/rt-object` and `crates/rt-dwarf`: import `cranelift-codegen`, `cranelift-frontend`, `cranelift-module`, `cranelift-object`, `regalloc2` and `target-lexicon` from one pinned Wasmtime commit, with its code generators and the writers of `object` and `gimli`, their tests first, dependencies replaced by workspace crates or the standard library (FR-001, SC-001)

## Phase 2: story 1, instructions (P1)

- [x] T002 [US1] `crates/rtc-codegen-cranelift/tests/insts/`: one IR test per instruction family with expected results, harness linking `rt-abi`; fail first (FR-001)
- [x] T003 [US1] `crates/rtc-codegen-cranelift/src/func.rs` and `insts.rs`: arithmetic, memory, unions, control (FR-001)
- [x] T004 [US1] `calls.rs`: direct, indirect, virtual and runtime calls with the platform conventions (FR-002)
- [x] T005 [US1] `exceptions.rs` and `crates/rtc-codegen-common/src/lsda.rs`: `try_call`, landing pads, LSDA (FR-002)
- [x] T006 [US1] frame pointers and `debugger` traps (FR-003)
- [x] T007 [US1] `object.rs`, `program.rs` and `crates/rtc-codegen-common/src/{rt_lines.rs, type_tables.rs, data.rs}`: read-only data, `.eh_frame`, `.rt_lines`, type tables in ELF objects (FR-004)
- [x] T008 [US1] `Backend::compile_module`, `Backend::compile_program`, `Backend::compile_program_object`, `Backend::name` for Cranelift (FR-008)
- [x] T009 [US1] ISA flags per target and `build.cpu` (FR-006)

## Phase 3: story 2, speed (P1)

- [x] T010 [US2] `crates/rtc-codegen-cranelift/src/lib.rs`: parallel compilation and the determinism test: two runs, same bytes (FR-005)
- [x] T011 [US2] `crates/rtc-codegen-cranelift/src/clif.rs`: `--emit clif` output, one file per module (FR-007)
- [ ] T012 [US2] `docs/tracking.md`: compile-time benchmark on a 300-line route module (SC-002)

## Phase 4: unions of arrays (story 1)

- [x] T013 [US1] `crates/rtc-codegen-cranelift/tests/insts/union_arrays.ir` first, then `crates/rtc-codegen-common/src/{layout.rs, type_tables.rs}`, `crates/rtc-codegen-cranelift/src/{memory.rs, unions.rs}` and `crates/rt-abi/src/alloc.rs`: a type id for each type of array and of promise (FR-001, FR-004)

## Phase 5: closing

- [ ] T014 M1, once 020 exists: `docs/tracking.md`: strict suite and 020 corpora with Cranelift on both targets; coverage of the crate at 95 % (SC-001, SC-003)

