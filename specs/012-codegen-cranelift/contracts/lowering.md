# Contract: IR to Cranelift

| IR | Cranelift |
| --- | --- |
| `iadd.checked` and friends | `sadd_overflow` / `uadd_overflow` then `brif` to the failure block |
| `iadd.wrapping` | `iadd` |
| `fadd`, `fsub`, `fmul`, `fdiv` | the same |
| `frem` | call to `fmod` of the runtime (ECMAScript remainder) |
| `load_field`, `store_field` | `load`, `store` with the offset of 010 |
| `store_field` of a pointer in a heap object | store then `call rt_write_barrier` when generations are on |
| `call` with unwind edge | `try_call` with the landing pad block |
| `call_virtual` | load vtable slot, `call_indirect` |
| `preempt_check` | load the flag from `RT_CORE`, `brif` to a block that calls `rt_preempt_yield` |
| `suspend` | return `Poll::Pending` from the resume function after saving the state |
| `span` | source location attached to the instruction |
