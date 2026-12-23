# Contract: the program object

A module compiles without knowing the others (FR-005), so it cannot number its types. The object
`@program` of `Backend::compile_program` holds what needs the whole program. It is made from the type fragments of the modules and the
order of their initializers, and changes only when one of those does.

| Symbol | Contents |
| --- | --- |
| `rt.type.<key>` | Two u32 in read-only memory: the id of the type, and how many ids it and its subclasses take from that one on |
| `rt.type.promise` | Two u32 in read-only memory: the first id of the promises and how many there are |
| `rt.vtable.<key>` | The vtable of the class (010 `contracts/layouts.md`) |
| `rt.constant.<module>.<N>` | The objects of the constant `N` of the module (015 FR-006), in one block of read-only memory |
| `rt_program_types` | The table of `TypeInfo::register_table` (011), in the section `.rt_types` |
| `rt_program_init` | `extern "C-unwind" fn() -> *mut u8`: runs the initializers of the modules in order; the runtime calls it once per core. It gives null, or the promise of `rt:start#@init` when a module waits (009 FR-015) |
| `rt_program_roots` | `extern "C" fn(visit: extern "C" fn(*mut u8, *mut u8, u8), context: *mut u8)`: calls `visit(context, address, ambiguous)` for each pointer among the module bindings of the core; `ambiguous` is 1 for the payload of a union |

- The section `.debug_gdb_scripts` names the script `rt_gdb.py` (017 `contracts/dwarf.md`).
- A module binding is a thread-local symbol of the module that declares it, with its name in the IR; each core has its own.
- The symbol of a function is its name in TypeScript with its module (017 `contracts/rt-lines.md`). A module names the functions of others, the runtime functions of
  010 and the symbols of this table as undefined symbols.
- The key of a type is the name of its shape and how each field is held: `cell{f64}` and `cell{ptr}` are two types. The key of
  an array is `array<…>` with the text of the type of its elements, and that of a promise is `promise<…>` with the text
  of the type of its value: `array<f64>`, `array<Point>`, `promise<(f64|str)>`. That text has the names of the shapes
  and never their numbers, which are of one module. The arrays of strings are not in the table; the runtime makes them
  too, and their id is 3 (010).
- A module gives the table the arrays and the promises that it makes and those that are members of its unions.
- A module gives the bytes of its constants with the places of their type ids, of their vtables and of the addresses of
  their objects. The program object writes the ids in the headers, which are immortal (011 FR-010).
- Ids start at 256 and follow the keys in alphabetical order, each class right before its subclasses. The promises
  come after the rest, and the arrays and the tuples after them, so that one range of ids has them all: `rt_value_is_array` looks for the id in it.
  `instance_of` compares the id in the header with the range of the class.
- `.rt_types` holds 32-bit words: the number of types and, for each one, its id, its size, the number of its pointers and
  their offsets, with the bit 0 set where the slot may hold something else. The bit 0 of the size is set in an array
  and in a tuple, and the bit 1 in the array of `unknown`.
- An array and a tuple have after their offsets the number of words of their places and those words, with which
  `rt_unknown_list` (010) reads any of them. An array has the size of an element and how it is held; a tuple has a 0 and
  then, for each element, its offset and how it is held. That last word has a bit for each way a value is held, in the
  order of the tags of a general union (010 `contracts/layouts.md`), the bit 16 for a value that may be `null` or
  `undefined` behind a tag, and the bit 17 for a general union.
