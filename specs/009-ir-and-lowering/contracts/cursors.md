# Contract: cursors of collections

A `for…of`, a spread and an array made from a collection of `std` ask the class for its entries with three methods, and
make no iterator (FR-007). Each entry has a number, `number` in the language core and `i64` in the other modules.

| Method | Gives |
| --- | --- |
| `first$()` | the number of the first entry, or a negative one when there is none |
| `after$(at)` | that of the entry after `at`, which may have been removed, or a negative one at the end |
| `value$(at)` | the value of the entry `at`, which the loop asks for right after its number |

- The three see the same entries as the iterator of the class: those that the body adds and removes are seen or left out
  in the same way.
- They are `protected`, so a program does not see them.
- `Map`, `Set`, the typed arrays, `Vec`, `HashMap`, `HashSet`, `Deque`, `BinaryHeap` and `BitSet` have them. A
  `BTreeMap` gives an iterator: what a loop over a tree keeps is a path, which no number holds.
- A class that writes its own `[Symbol.iterator]` over one of these is asked for its iterator, and so is a value that may
  be of such a class or an array.
