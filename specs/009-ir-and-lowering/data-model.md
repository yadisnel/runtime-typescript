# Data model: 009 IR and lowering

## Async state struct

| Field | Meaning |
| --- | --- |
| state | u32, the suspension point to resume at |
| promise | the promise this function returns |
| parent | continuation of the awaiting caller, for async stack traces (005) |
| live values | one field per value live across a suspension point |
| pending completion | for `finally` across `await` |

## Vtable

Class id (u32), superclass vtable pointer, slots in declaration order, `toString` and the well-known symbol slots
(`Symbol.iterator`, `Symbol.asyncIterator`, `Symbol.dispose`, `Symbol.asyncDispose`).
