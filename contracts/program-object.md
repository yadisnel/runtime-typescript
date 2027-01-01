# Contract: the program object

A module compiles without knowing the others, so it cannot number its types. The object
`@program` of `Backend::compile_program` holds what needs the whole program. It is made from the type fragments of the modules and the
order of their initializers, and changes only when one of those does.

| Symbol | Contents |
| --- | --- |
| `rt.type.<key>` | Two u32 in read-only memory: the id of the type, and how many ids it and its subclasses take from that one on |
| `rt.type.promise` | Two u32 in read-only memory: the first id of the promises and how many there are |
| `rt.vtable.<key>` | The vtable of the class (`contracts/layouts.md`) |
| `rt.places.<hash>` | A list of shapes that some code looks for an object in, in read-only memory: a u32 with the first id that it speaks of, a u32 with how many, and a u16 for each one with the place of its type in the list, or the length of the list for none. One more after them is for any other id. The hash is the FNV-1a of 128 bits of the keys, with a zero byte after each one |
| `rt.constant.<module>.<N>` | The objects of the constant `N` of the module, in one block of read-only memory |
| `rt_program_types` | The table of `TypeInfo::register_table`, in the section `.rt_types` |
| `rt_program_init` | `extern "C-unwind" fn() -> *mut u8`: runs the initializers of the modules in order; the runtime calls it once per core. It gives null, or the promise of `rt:start#@init` when a module waits |
| `rt_program_roots` | `extern "C" fn(visit: extern "C" fn(*mut u8, *mut u8, u8), context: *mut u8)`: calls `visit(context, address, ambiguous)` for each pointer among the module bindings of the core; `ambiguous` is 1 for the payload of a union |
| `rt_program_handler` | The address, in read-only memory, of the `extern "C-unwind" fn() -> *mut u8` that starts the `fetch` of the program for the request that `rt_request_taken` names, or zero in a program that serves nothing. The promise it gives is never rejected |
| `rt_program_settings` | What the tables `server`, `limits`, `gc`, `blocking` and `jobs` of `rt.toml` set, with `security.headers`, `security.csp`, `security.hsts` and `security.frame`, as a C string with a line `key=value` for each key that the project gives. The sizes are in bytes, the times in microseconds and `server.hostname` is an address. `routing.base_path`, `routing.trailing_slash` and `routing.rules` have the paths: a rule for each `[[redirects]]` and then for each `[[rewrites]]`, with U+001E between them. Each one has, with U+001F between its fields, `permanent`, `temporary` or `rewrite`, its source, its destination and its conditions, whose type, key and value have U+001D between them. A development build has the line `build.mode=development` too, and a program with `observability.profiling` a line `type.<id>=<name>` for each of its types. A program that calls `defineConfig` has `config.defined=true` |

- The section `.debug_gdb_scripts` names the script `rt_gdb.py`, and `.debug_info` has the numbers of the types for
  the debuggers (`contracts/dwarf.md`).
- A module binding is a thread-local symbol of the module that declares it, with its name in the IR; each core has its own.
- The symbol of a function is its name in TypeScript with its module (`contracts/rt-lines.md`). A module names the functions of others, the runtime functions of
  `api-rt-abi.md` and the symbols of this table as undefined symbols.
- The key of a type is the name of its shape and the type of each field: `cell{f64}` and `cell{str}` are two types, and
  so are `cell{str}` and `cell{ptr}`, which take the same bytes. The key of an array is `array<…>` with the text of the
  type of its elements, and that of a promise is `promise<…>` with the text of the type of its value: `array<f64>`,
  `array<Point>`, `promise<(f64|str)>`. That text has the names of the shapes and never their numbers, which are of one
  module. The arrays of strings are not in the table; the runtime makes them too, and their id is 3.
- A module gives the table the arrays and the promises that it makes and those that are members of its unions.
- A module gives the bytes of its constants with the places of their type ids, of their vtables and of the addresses of
  their objects. The program object writes the ids in the headers, which are immortal.
- Ids start at 256 and follow the keys in alphabetical order, each class right before its subclasses. The promises
  come after the rest, and the arrays and the tuples after them, so that one range of ids has them all: `rt_value_is_array` looks for the id in it.
  `instance_of` compares the id in the header with the range of the class.
- `.rt_types` holds 32-bit words: the number of types and, for each one, its id, its size, the number of its pointers and
  their offsets, with the bit 0 set where the slot may hold something else. The bit 0 of the size is set in an array
  and in a tuple, and the bit 1 in the array of `unknown`. The bit 2 is set in the class `Error` and in
  those that extend it.
- Each type has after its offsets the number of words of its places and those words, with which `rt_unknown_list` and
  `rt_clone_list` read its objects. An array has the size of an element and how it is held; a tuple and an object
  with fields have a 0 and then, for each one, its offset and how it is held. A promise has none. That last word has a bit
  for each way a value is held, in the order of the tags of a general union (`contracts/layouts.md`), the bit 16 for a
  value that may be `null` or `undefined` behind a tag, and the bit 17 for a general union.
