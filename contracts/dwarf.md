# Contract: DWARF of a module

The object of each module has its DWARF 5 in 32-bit form: `.debug_info`, `.debug_abbrev`, `.debug_line`,
`.debug_line_str`, `.debug_str`, `.debug_rnglists` and `.debug_loclists`. `rtc_codegen_common::dwarf::add` writes it. The
linker relocates it, and leaves it out with `--strip`.

The program object has the section `.debug_gdb_scripts` with one entry, the Python file `rt_gdb.py`. `gdb` looks for it
in its source path and asks for it to be in `auto-load safe-path`. `rt debug` loads it by its path.

## Unit, lines and functions

- The unit has the path of the module as its name, `.` as its directory, C11 as its language and one range for each
  function. The output has no path of the machine that builds it.
- The line program has one sequence for each function, with the rows of `.rt_lines`. The files are the ones of the module
  and those whose code it inlines, `rt:<module>/<file>.ts` for `std/`. The second row ends the prologue.
- A function has its symbol as its name (see [rt-lines.md](./rt-lines.md)), its code, its result, its declaration, and
  the canonical address of its frame as its base. A function that the compiler added is artificial.
- Its parameters come first and then its variables. The location of each one is a list. In a range it is a register, a
  place of the frame, the address of one for an object that is in the frame, the pieces of a value of several scalars, or
  the address of a field for a variable in a cell or in the environment of a closure. A range without a place is a
  variable optimized out. An object with a place of the frame for itself is known up to the end of the function.
  An object that only its own function reads goes away in a release build, and a variable that named it has no entry. A
  development build keeps the ones that the variables of the program name.
- An inlined call is an entry of the function that has its code, or of the call whose code it was in, with the code it
  takes, the place of the call and the variables of its function. The name and the declaration of the function are in one
  entry of the unit for all its calls. A call that left no code has no entry.
- A variable whose type is that of any object, as one of an interface is, has the type of the object that the code gives
  it. When the code gives it objects of two types, or does not say which one it has, its type is a pointer to `object`.
- A binding of the module is a variable of the unit at the address of its global.

## Types

| Type | Entry |
| --- | --- |
| `boolean`, `u8`, `i16`, `i32`, `i64`, `f32`, `number` | A base type with that name; `lldb` shows the name that C has for it |
| `bigint`, `null`, `undefined` | A typedef with that name, of `i64` the first one and of `address` the others |
| `string` | A pointer to a structure `string` with `byteLength`, `length`, `flags` and `bytes` |
| `T[]` | A pointer to a structure `T[]` with `length`, `capacity` and `elements`, a pointer to the first one |
| An object type or a class | A pointer to a structure with its name and its fields, those of the superclass first; an optional field `x` with a presence bit has also a member `x?` of one bit |
| `Promise<T>` | A pointer to a structure `Promise<T>` with `state`, `reason` and `value` |
| A function type | A structure `(A) => R` with `code` and `environment` |
| An object of any type | A pointer to a structure `object` without fields |
| A union held as one pointer | A typedef, of the type of its only member that is an object or else of `object` |
| `T \| null \| undefined` with a tag | A structure with `tag`, an enumeration of `value`, `null` and `undefined`, and `value` |
| Any other union | A structure with `tag`, an enumeration whose names are the members held in each way, and `value`, a union with a member of each of those names |

A union has its members separated by ` | ` as its name. The word of a `bigint` and the values 0 of `null` and 8 of
`undefined` are the ones of `contracts/layouts.md`; the scripts of `toolchain/debug` print them as in TypeScript.

## The type of an object from its header

The first four bytes of an object are the number of its type, which only the program object knows. Two things lead from
that number to its structure, and both have the name `rt_type_<hash>`, with the FNV-1a of 128 bits of the key of the
type and a zero byte after it. `string` is the key of a string, and `array<str>` the one of an array of strings.

- The program object has a unit, `@program`, with an enumeration `rt_types` of 4 bytes. It has one enumerator for each
  type of the program, for strings and for arrays of strings, with the number of the type as its value.
- The unit of a module has a typedef with that name for each type of object that the module makes, of the pointer to its
  structure. A module that makes no object has none.

The scripts of `toolchain/debug` show an `object` with the fields that its header says. In `lldb`, `v user->name` reads
one of them, and `v -P 1 user->tags` the elements of an array. In `gdb`, `$rt(user)` is the object as one of its own
type, and `p $rt(user).name` reads the field. An array
that the runtime made with the number of the arrays of strings and whose elements are not pointers stays an `object`. The
LLVM back end describes no variables, so it writes neither the enumeration nor the typedefs.
