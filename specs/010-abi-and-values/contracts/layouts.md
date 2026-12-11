# Contract: layouts

| Kind | Layout | Size and alignment |
| --- | --- | --- |
| `boolean` | 1 byte, 0 or 1 | 1, 1 |
| `i32`, `u32`, `f32` | native | 4, 4 |
| `i64`, `u64`, `f64`, `number` | native | 8, 8 |
| `u8` | native | 1, 1 |
| Pointer types (objects, strings, arrays, closures' environment) | address; 0 `null`, 8 `undefined` | 8, 8 |
| Primitive or small `T \| null \| undefined` | tag (0 value, 1 null, 2 undefined) + value | size of T + alignment of T, align of T |
| General union | tag u8 + payload of the largest member (boxed above 16 bytes) | ≤ 24, 8 |
| Object and class | header (8), vtable pointer if needed (8), fields in declaration order with natural alignment and padding | multiple of 8 |
| Array | header (8), length i64, capacity i64, buffer pointer | 32, 8 |
| Closure | code pointer, environment pointer | 16, 8 |
| `bigint` | inline 62-bit tagged or pointer to limbs | 8, 8 |
| `decimal` | coefficient 96 bits, sign 1 bit, scale 5 bits, 26 bits zero | 16, 16 |

Field order rule: declaration order; for classes, superclass fields first. Padding is never reordered away for classes;
for anonymous object types the shape keeps declaration order as well, so `JSON.stringify` and `Object.keys` follow it.
