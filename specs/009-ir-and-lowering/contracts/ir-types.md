# Contract: IR types and instructions

## Types

`i1`, `i8`, `i16`, `i32`, `i64`, `f32`, `f64`, `ptr` (collected pointer), `rawptr` (not collected), `str`, `struct
<shape id>`, `union <id>` (tag and payload), `array <elem>`, `closure <signature>`, `promise <T>`, `void`.

## Instruction families

| Family | Instructions |
| --- | --- |
| Constants | `iconst`, `fconst`, `strconst`, `null`, `undefined` |
| Arithmetic | `iadd`, `isub`, `imul`, `idiv`, `irem` with `checked` or `wrapping`; `fadd`, `fsub`, `fmul`, `fdiv`, `frem`; bitwise; conversions |
| Comparison | `icmp`, `fcmp`, `strcmp`, `streq` |
| Memory | `alloc_stack`, `alloc_arena`, `alloc_heap`, `load_field`, `store_field`, `load_elem`, `store_elem`, `array_len` |
| Unions | `make_union`, `union_tag`, `union_payload` |
| Calls | `call`, `call_indirect`, `call_virtual`, `call_runtime`, each with an optional unwind edge |
| Control | `jump`, `branch`, `switch`, `return`, `throw`, `unreachable` |
| Async | `suspend`, `resume_point`, `promise_new`, `promise_resolve`, `promise_reject` |
| Scheduling | `preempt_check`, `safepoint` |
| Debug | `span` (attached to every instruction) |
