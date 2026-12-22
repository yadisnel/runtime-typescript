# Specification 017: Debugging and stack traces

**Branch**: `017-debugging-and-stack-traces` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M4 ·
**Source**: design document section 4.4; decisions D-024.

## Summary

The executable carries DWARF 5 information that points to the lines of the original `.ts` files, so `gdb`, `lldb` and
`perf` show TypeScript names and lines. It also carries `.rt_lines`, a compact table of its own that maps code
addresses to function, file, line and column, so that exception stack traces and the stall detector print TypeScript
locations even in a stripped executable. Variables of TypeScript types are described in DWARF so a debugger can print
strings, arrays and objects. The runtime writes a `perf` map for the code it does not know at link time and supports
`perf record --call-graph fp` through frame pointers.

## User stories

### Story 1: a debugger that shows my TypeScript (P1)

As a developer, I want to set a breakpoint on `src/routes/users.ts:12` in `gdb` or `lldb` and see my variables.

Independent test: a script drives `gdb` in batch mode: break on a line, run a request, print a string, an `i64` and an
object.

Acceptance scenarios:

1. Given a development build, when `gdb` breaks on a TypeScript line, then `bt` shows TypeScript function names and
   lines, and `p user.name` prints the string.

### Story 2: profiles in TypeScript (P1)

As someone who tunes an rt server, I want `perf` flame graphs with TypeScript names.

Independent test: `perf record -g` on the `rest-api` example under load; `perf report` shows the handler names.

## Requirements

### Functional requirements

- **FR-001**: Development and release builds emit DWARF 5 line tables mapping instructions to `.ts` and `.tsx` lines
  and columns, with inlined-call information for functions inlined by 008 and by LLVM.
- **FR-002**: DWARF describes TypeScript types: structs for object types and classes with their fields, strings (a
  pretty-printer script for `gdb` in Python and one for `lldb`, shipped in the toolchain and referenced by a
  `.debug_gdb_scripts` section), arrays with their length, unions with their tag, numeric types with their width. It
  also has the variables of each function, the ones a closure captures included, with the places where the generated
  code holds them, and the bindings of the modules. `contracts/dwarf.md` has the form of each one.
- **FR-003**: Function names in DWARF and in the symbol table are the TypeScript names qualified by module path
  (`src/routes/users.ts::GET`), with closures named `<enclosing>::{closure#N}` and async resume functions named after
  their function. `contracts/rt-lines.md` has the name of every kind of function.
- **FR-004**: `.rt_lines` maps every code range to function, file, line and column, with delta-encoded rows; the first
  lookup orders the functions by address, and lookups are O(log n); the table survives `--strip` (D-024).
- **FR-005**: Stack traces of errors (005), panics (002), the stall detector (002) and `RT_BACKTRACE` dumps use
  `.rt_lines`. A panic prints the calls of the program after the stack of the runtime, and the report of a stall has the
  function, file, line and column next to the address of each frame of compiled code. The report runs in a signal
  handler, so its lookup takes no memory and no lock. `RT_BACKTRACE=full` asks for every frame; any other value is the
  same as none.
- **FR-006**: Frame pointers are on in every function (012, 052), so `perf record --call-graph fp` works.
- **FR-007**: `SIGQUIT` makes every core dump its current stack and the list of in-flight requests with their age to
  standard error, without stopping the process.
- **FR-008**: `rt debug <app> [-- args]` starts `gdb` (or `lldb` with `--lldb`) with the pretty printers loaded and the
  source paths mapped to the project.

### Success criteria

- **SC-001**: The `gdb` and `lldb` scripted sessions of story 1 pass on both targets.
- **SC-002**: `perf report` on the `rest-api` profile attributes at least 90 % of samples in application code to named
  TypeScript functions.
- **SC-003**: `.rt_lines` is under 3 % of the executable size for `examples/fullstack`.

## Edge cases

- A variable whose value no code reads any more is optimized out: the back ends keep no value for the debugger.
- Code generated from JSX: lines map to the JSX element's line.
- Code of `std/`: paths are `rt:<module>/<file>.ts`.
