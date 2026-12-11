# Data model: 007 Type checker

See `contracts/typed-ir.md`. Internal tables: symbols (`SymbolId` → declaration, flags, type), types (`TypeId` →
structure, interned), relation cache (`(source, target, relation)` → result), flow nodes per function, instantiation
cache (`(generic, args)` → `TypeId`), and module summaries (`ModuleId` → exports, hash).
