# Data model: 010 ABI and value representation

See `contracts/layouts.md`. The core context `RT_CORE` holds: core id, heap pointer, current arena pointer (or null),
microtask queue, preemption flag pointer, unhandled rejection list, `Math.random` state, and the current request's trace
context.
