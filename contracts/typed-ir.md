# Contract: the typed IR handed to the analysis

- `Program`: modules in initialization order, a symbol table and a type table. The order is that of the module graph,
  with the modules of the language before the first one that reads them and the one of the application last. `Program::runs(file)` says whether a server runs a
  module; those that it does not run are after the others.
- `TypeId`: an interned type; for generic code the IR keeps the generic body once and the list of instantiations
  reachable from the entry points, each with its type arguments.
- Every expression node has its `TypeId` after narrowing and generic resolution at that use.
- Every name reference has a `SymbolId` with its declaration, kind (local, parameter, module binding, import, class
  member, enum member) and, for members, the declaring type.
- Every call has the resolved callee: function symbol, method with its receiver type, closure value, or overload index.
- The name of a function with overloads has the type of those. `implementation_at(file, span)` gives the type of the
  function that implements them, `overload_at(file, span)` the overload that a call or a `new` goes through, and
  `ClassIr::overloads` the construct signatures of a class whose constructor has several.
- A call of a member of an array, a string or another value of the library whose receiver may also be some other object
  stays as it is written. `kinds_at(file, span)` gives what it runs for each type of the library that the receiver may be
  of: that type, the function of `std/lang/` with its type arguments, or no function for the `push` of an array.
  `rtc_types::lists::Lists` says whether an object type takes a list and which primitives it takes.
- Spans are kept on every node for diagnostics and `.rt_lines`.
- The IR has the program as it was written, which is what the linter, the language server and every message read. The
  compiler reads `Checked::link`, where a call of a member of the language core is a call of its function in `std/lang/`
  and an enum is a constant. A class that extends one of the library has the class of `std/lang/` as its base there,
  and a private member `#x` that a class declares over the `#x` of a base has a name of its own.
- The IR is `rtc_types::ir::Program`, in `Checked::program`. It keeps the syntax tree of each module that parsed and
  answers by node: `type_of(file, expr)`, `symbol_of(file, ident)`, `callee_of(file, call)` and `context_of(file, span)`, keyed by the node's
  file, span and kind. Modules come dependencies first; the entry points are the modules no other module imports, or
  the first module when every module is in an import cycle.
