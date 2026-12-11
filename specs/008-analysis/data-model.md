# Data model: 008 Analysis

| Table | Key | Value |
| --- | --- | --- |
| Shapes | type id | field list with offsets, size, alignment, presence bitmap size, shape id |
| Instantiations | generic id and type arguments | instantiation id, merged-into id |
| Call targets | call node | direct function id or vtable slot |
| Inline | call node | inline yes or no, reason |
| Number representation | binding id | `i64` or `f64`, proof kind |
| Allocation region | allocation node | `stack`, `arena`, `heap`, `both` with reason |
| Purity | function id | `pure`, `reads-only`, `impure` |
| Concatenation loops | loop id | buffer variable |
