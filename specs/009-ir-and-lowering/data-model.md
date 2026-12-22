# Data model: 009 IR and lowering

## Async state struct

| Field | Meaning |
| --- | --- |
| state | i32, 0 before the first wait and then the number of the suspension point to resume at |
| promise | the promise this function returns |
| live values | the values live across a suspension point; two of the same type that are never live together share a field |

A pending completion of a `finally` is one of the live values. The async stack trace of 005 goes from a state to its
promise and from the promise to the states that wait for it, through its continuations.

## Vtable

Class id (u32), superclass vtable pointer, slots in declaration order, `toString` and the well-known symbol slots
(`Symbol.iterator`, `Symbol.asyncIterator`, `Symbol.dispose`, `Symbol.asyncDispose`).
