# Data model: 019 Language core

`Map` and `Set`: an insertion-ordered hash table (entries array plus an index of `u32` slots with linear probing),
deleted entries marked and compacted when they exceed half of the entries; iteration follows the entries array, so an
iterator survives inserts and deletes as ECMAScript requires. `Date`: an `f64` time value. `RegExp`: the pattern, the
flags, `lastIndex` and the per-core compiled program.

A member of `std/lang/`: the symbol of its function, its type, its file, its type parameters (each with the parameter its
default names and the arguments that have it as their type) and, when it only forwards to a native function, that one. The
members of the values and those of a global are kept by the pair of the global and the name with its suffix.
