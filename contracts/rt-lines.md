# Contract: `.rt_lines`

The object `@lines` of `rtc_codegen_common::rt_lines::object` has the table of the whole program in the section `.rt_lines`,
under the symbol `rt_program_lines`. The start of the program gives its address to `rt_abi::symbolize::set_table`. The
section is loaded, so `--strip` keeps it.

Numbers are little-endian; places are bytes from the start of the table.

| Part | Content |
| --- | --- |
| Header | magic `RTLN`, version u16 (2), u16 zero, and three u32: the size of the table, the number of functions and the number of files |
| Functions | per function, three u32: how far it is from the table (signed, a relocation relative to the table), its size and the place of its record |
| Files | per file, u32: the place of its path |
| Texts | a length in LEB128 and the bytes in UTF-8, each text once |
| Records | per function, in unsigned LEB128: flags (bit 0: the compiler added the function), the place of its name and the number of inlined calls; per call, the flags and the place of the name of its function, the file, the line and the column of the call, and the inlined call it is in, from 1, or 0; then the number of rows and the rows |

- A row has the bytes since the row before, times four, plus one when the file changes and two when the inlined call
  changes; the index of the file when it changes; the number of the inlined call that brought the code, or 0, when it
  changes; the lines since the row before in signed LEB128; and the column. The first row counts from the offset, the file
  and the line 0. A row holds up to the next one.
- An instruction of an inlined call has one frame for its function, one for each call around it and one for the function
  that has the code. `Error.stackTraceLimit` counts them all.
- The functions are in the order of the modules, and the linker decides where each one goes. The first lookup of the
  process orders their indices by address, and each lookup is a binary search among them and a walk of the rows of one
  function.
- The name of a function is the one of the stack of an error (`contracts/stack-format.md`).

## Names of functions

The symbol of a function and its name in DWARF come from its name in the IR (`rtc_codegen_common::names::symbol`).

| IR | Symbol and DWARF | Stack |
| --- | --- | --- |
| `src/a.ts#GET` | `src/a.ts::GET` | `GET` |
| `src/a.ts#GET.@arrow`, `src/a.ts#GET.@arrow@2` | `src/a.ts::GET::{closure#0}`, `src/a.ts::GET::{closure#1}` | `<anonymous>` |
| `src/a.ts#GET.@function` | `src/a.ts::GET::{function#0}` | `<anonymous>` |
| `src/a.ts#User.save`, `src/a.ts#User.@static.load` | `src/a.ts::User.save`, `src/a.ts::User.static load` | `User.save`, `User.load` |
| `src/a.ts#User.@get.name`, `src/a.ts#User.@set.name` | `src/a.ts::User.get name`, `src/a.ts::User.set name` | `get User.name`, `set User.name` |
| `src/a.ts#User.@constructor` | `src/a.ts::User.constructor` | `new User` |
| `src/a.ts#@init` | `src/a.ts::{init}` | `<module>` |
| `src/a.ts#@init.fetch`, a method of an object that the module writes | `src/a.ts::{init}.fetch` | `fetch` |
| `src/a.ts#load.@resume`, the code of an `async` function that waits | `src/a.ts::load.{resume}` | `load`; the function `src/a.ts#load`, which only starts it, is left out |
| `src/a.ts#load.@value` and other names with `@` | `src/a.ts::load.{value}` | left out: the compiler added it |

The compiler writes a decorated class again. Its members keep their names, and what it adds to call the
decorators has the segment `@decorated`, as in `src/a.ts#Shop.@decorated.sell`.

The stack does not show type arguments.
