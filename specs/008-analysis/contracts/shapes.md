# Contract: shapes

The size and the alignment of each representation and the order of the fields are those of 010
`contracts/layouts.md`; `rtc-analysis` applies them in `repr.rs` and `layout.rs`.

| Question | Rule |
| --- | --- |
| Shape of an object literal | the one of the object type it is checked against, in the order that type declares; in a union, the first member with every name the literal writes |
| Accessor of an object literal | one function field for the getter (`get name`) and one for the setter (`set name`) |
| Shape of a class | one level of fields per class, from the root down; a field declared again keeps the place of its superclass |
| Shared shape id | literals and tuples with the same fields, held the same way, in the same order; a class has a shape of its own |
| Numbering of a union's members | by representation, in the order of `Repr` |

Object types are structural, so a value can have more fields than the type it is read through, in another order. A read
is `Fixed` when every shape the type admits holds the field at one place, and `ByShape` otherwise: the lowering picks
the place by the shape id in the header. An optional field assigned through a type gets a place in every object that
type admits.
