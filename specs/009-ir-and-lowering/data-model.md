# Data model: 009 IR and lowering

## Async state struct

| Field | Meaning |
| --- | --- |
| state | i32, 0 before the first wait and then the number of the suspension point to resume at |
| promise | the promise this function returns; the state of a generator has none |
| live values | the values live across a suspension point; two of the same type that are never live together share a field |

The state of a generator is 0 before its first `next`. When the generator also waits, the state has the arguments of the
call that goes on with it. The object that the program sees is one of `std/lang/generator.ts`: it holds the function that
goes on with the body, and knows whether the body has begun, runs or has ended.

A pending completion of a `finally` is one of the live values. The async stack trace of 005 goes from a state to its
promise and from the promise to the states that wait for it, through its continuations.

## Vtable

Class id (u32), superclass vtable pointer, slots in declaration order, `toString` and the well-known symbol slots
(`Symbol.iterator`, `Symbol.asyncIterator`, `Symbol.dispose`, `Symbol.asyncDispose`).
