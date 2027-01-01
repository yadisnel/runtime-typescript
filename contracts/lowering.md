# Contract: IR to Cranelift

| IR | Cranelift |
| --- | --- |
| `iadd.checked` and friends | `sadd_overflow` / `uadd_overflow` then `brif` to the failure block |
| `iadd.wrapping` | `iadd` |
| `fadd`, `fsub`, `fmul`, `fdiv` | the same |
| `frem`, `fpow` | call of `rt_number_remainder`, `rt_number_power`; an `f32` goes through `f64` |
| `iadd.or_null` and friends | the same instruction as the checked one; its overflow flag is the tag of the `T \| null` that results |
| `idiv`, `irem` | a test of the divisor with a branch to `rt_div_zero_fail`, then `sdiv` or `udiv`; the quotient of the least integer by −1 overflows |
| arithmetic of 8 and 16 bits | the operation in 32 bits, then `ireduce`; it overflows when the reduced value, widened again, is another |
| `ishl`, `sshr`, `ushr`, `rotl` | the same; the count is taken modulo the width |
| `fmin`, `fmax` | the same: a `NaN` gives `NaN`, and −0 is less than 0 |
| `popcnt`, `clz`, `ctz`, `bswap` | the same; an integer of 8 or 16 bits is counted in 32, and `ctz` of 0 is its width |
| `strcmp`, `streq` | call of `rt_string_compare`, `rt_string_equals` |
| `toint` | `fcvt_to_sint_sat` to 64 bits; a value outside that range calls `rt_number_to_int32` |
| `ftosi`, `ftoui` | `fcvt_to_sint_sat`, `fcvt_to_uint_sat`, and a clamp for 8 and 16 bits |
| `strconst`, `bigconst` | the address of an immortal object in read-only memory; a `bigint` of 62 bits is an immediate |
| `bytesconst` | the address of the bytes in read-only memory, after an immortal header and their length |
| `alloc_heap`, `alloc_arena` | call of `rt_alloc_heap`, `rt_alloc_arena` or `rt_alloc_array`, with the id of the type, then the store of the vtable pointer |
| `alloc_stack` | a stack slot, zeroed, with an immortal header |
| `load_field`, `store_field` | `load`, `store` with the offset |
| `store_field.barrier`, `store_elem.barrier`, `array_push.barrier` | `call rt_write_barrier`, then the store; the payload of a union goes to the barrier only when its tag says it is a pointer |
| `array_truncate` | the store of the length |
| `make_union`, `union_tag`, `union_payload` | the representation; `union_tag` reads the header of the object when two members are pointers |
| `instance_of` | the id in the header, compared with the range of `rt.type.<key>` |
| `shape_index` | the id in the header less the first one of `rt.places.<hash>`, no more than its count, and the read of that place in the table |
| `load_constant` | the address of `rt.constant.<module>.<N>`, which the program object defines |
| `load_global`, `store_global` | `tls_value` of the binding, then `load` or `store` |
| `call` with unwind edge | `try_call` with a landing pad that calls `rt_catch` and jumps to the block of the edge |
| `throw` with unwind edge | `jump` to its block |
| `call_virtual` | load vtable slot, `call_indirect` |
| `preempt_check` | call of `rt_need_preempt`, `brif` to a cold block that calls `rt_preempt_yield`; LLVM reads what `rt_preempt_monitor` points at instead of the first call |
| `breakpoint` | call of `rt_debugger_attached`, `brif` to a cold block that stops the thread in its debugger: `int3` in x86_64, and in arm64 the system calls `gettid` and `tkill` with `SIGTRAP`, because `gdb` does not go on after a `brk`; nothing in a release build |
| `suspend` | none: the state machines of the lowering replace it before the back end |
| `promise_wait` | a call of `rt_await` with the address of the function |
| `promise_state`, `promise_value`, `promise_reason` | loads at the offsets |
| `promise_of` | the id in the header, compared with `rt.type.promise<…>`, or with `rt.type.promise` for any of them |
| `array_of` | the id in the header, compared with `rt.type.array<…>`, or with the id of the arrays of strings |
| `promise_new`, `promise_resolve`, `promise_reject` | calls of the functions; the value goes by address |
| `safepoint` | nothing: the collector runs only inside calls |
| `span` | source location attached to the instruction |

## Values

- A value of the IR is one Cranelift value per scalar of its layout: one for a number or a pointer, two for a closure,
  a tag and the words of the payload for a union. `null` is 0 and `undefined` is 8 where they are a value of their own.
- A parameter takes one argument per scalar, with the C calling convention. A result of more than two scalars goes through
  the address of a buffer of the caller, passed before the other arguments; the scalars are at their offsets in the layout.
- Integers of less than 32 bits are zero-extended by the caller.
