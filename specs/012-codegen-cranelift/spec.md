# Specification 012: Cranelift code generation

**Branch**: `012-codegen-cranelift` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 · **Source**: design
document sections 4.1 (codegen), 6.6 and the decision box of 6.6; decisions D-046, D-051, D-052.

## Summary

Development builds (`rt dev`, `rt check --run`, `rt test`, `rt run`) generate machine code with Cranelift, which compiles
in milliseconds. There is no interpreter: the code tested in development has the semantics of the release executable
(principle III). This specification lowers every IR instruction of 009 to Cranelift IR for x86_64 and aarch64, emits one
object file per module with its unwind tables, frame pointers, the static type tables of the collector and the
`.rt_lines` table, and runs module compilation in parallel.

## User stories

### Story 1: every IR instruction compiles (P1)

As a compiler developer, I want each IR instruction lowered to Cranelift with a test, so that the back end covers the
whole IR.

Independent test: one IR test function per instruction, compiled, run and compared with its expected result on both
targets.

Acceptance scenarios:

1. Given `iadd.checked` in a development build, when it overflows, then control goes to the overflow failure path.
2. Given a function with a landing pad, when an error is thrown through it, then `catch` runs.

### Story 2: compiling in milliseconds (P1)

As a developer, I want a one-module change to compile fast enough for the 300 ms save-to-reload target of chapter 14.

Independent test: change one route of `examples/modules-200`; the Cranelift phase for that module takes under 30 ms.

## Requirements

### Functional requirements

- **FR-001**: Every instruction family of 009's IR lowers to Cranelift IR with the semantics of `contracts/lowering.md`;
  checked arithmetic uses Cranelift's overflow-detecting instructions and a branch to the failure function.
- **FR-002**: Calls use the System V and AAPCS64 conventions (010); calls with an unwind edge use Cranelift's exception
  support (`try_call`) to produce landing pads, with the LSDA emitted for `rt_personality` (005).
- **FR-003**: Every function keeps frame pointers (`preserve_frame_pointers`), so error stacks and profilers walk them.
- **FR-004**: Each module becomes one ELF relocatable object through `cranelift-object`, with `.eh_frame` and the module's
  read-only data. Beside it go its `.rt_lines` entries (017) and its types; the types of all the modules become the type
  info table of the collector (011), the vtables and the ids of `contracts/program-object.md` in one more object.
- **FR-005**: Modules compile in parallel on the host cores; the output for a module depends only on its IR and the
  options (deterministic bytes), so the cache of 018 can store it.
- **FR-006**: The flags are `opt_level = "speed"` with the Cranelift verifier on in compiler debug builds; target ISA
  features are the baseline of each target (x86-64-v2, armv8.0-a) unless `build.cpu` names another level.
- **FR-007**: `rt build --emit clif` writes the Cranelift IR of each function to `.rt/clif/`.
- **FR-008**: The back end implements the `Backend` trait of `contracts/api-backend.md`, which LLVM (052) implements too.

### Success criteria

- **SC-001**: Every instruction test passes on both targets.
- **SC-002**: Cranelift compiles a typical 300-line route module in under 30 ms on one host core.
- **SC-003**: The strict suite and the corpora of 020 pass with Cranelift on both targets.

## Edge cases

- Functions with over 10,000 IR blocks (generated tables): compiled with the same flags; the test corpus includes one.
- `debugger` statements: `brk` or `int3` in development builds.
