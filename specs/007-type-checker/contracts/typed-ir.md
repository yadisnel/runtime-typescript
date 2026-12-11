# Contract: the typed IR handed to the analysis

- `Program`: modules in initialization order, entry points, a symbol table and a type table.
- `TypeId`: an interned type; for generic code the IR keeps the generic body once and the list of instantiations
  reachable from the entry points, each with its type arguments.
- Every expression node has its `TypeId` after narrowing and generic resolution at that use.
- Every name reference has a `SymbolId` with its declaration, kind (local, parameter, module binding, import, class
  member, enum member) and, for members, the declaring type.
- Every call has the resolved callee: function symbol, method with its receiver type, closure value, or overload index.
- Spans are kept on every node for diagnostics and `.rt_lines`.
