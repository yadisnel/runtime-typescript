# Resolution corpus of 006

Each folder is one case: `project/` is the project, `deps/` holds dependency folders, and `case.txt` gives the
context (`rtx`, `dependency <name> <folder> [export <key>=<file>]…`, `crate <name>`), the importing module
(`from <root> <path>`) and one line per import: `import <specifier> [json] -> <kind> <root> <path>` or
`-> error <code>`. `_toolchain/std/` is the toolchain of every case, and `tests/corpus.rs` of `rtc-resolve` checks each
import against its line.
