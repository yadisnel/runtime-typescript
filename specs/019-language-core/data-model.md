# Data model: 019 Language core

`Map` and `Set`: an insertion-ordered hash table (entries array plus an index of `u32` slots with linear probing),
deleted entries marked and compacted when they exceed half of the entries; iteration follows the entries array, so an
iterator survives inserts and deletes as ECMAScript requires. `Date`: an `f64` time value. `RegExp`: the pattern, the
flags, `lastIndex` and the per-core compiled program.
