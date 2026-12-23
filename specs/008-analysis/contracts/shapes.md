# Contract: shapes

The size and the alignment of each representation and the order of the fields are those of 010
`contracts/layouts.md`; `rtc-analysis` applies them in `repr.rs` and `layout.rs`.

| Question | Rule |
| --- | --- |
| Shape of an object literal | the one of the object type it is checked against, in the order that type declares; in a union, the first member with every name the literal writes |
| Accessor of an object literal | one function field for the getter (`get name`) and one for the setter (`set name`); a value when a later spread has the property |
| Shape of a class | one level of fields per class, from the root down; a field declared again keeps the place of its superclass |
| Shape of a generic class | one per list of type arguments |
| Class written in a function | its first own field, `@class.N`, points to what the class captures and to its statics |
| Error class and its subclasses | always a vtable pointer, also when no method is overridden, and the hidden field `@trace` as the last own field of `Error`: the layout the runtime gives its own errors |
| Rest of an object pattern | the shape of an object literal with the properties the pattern does not name |
| Shared shape id | literals and tuples with the same fields, held the same way, in the same order, and with functions of the same type, since a function is called with the signature it was made with; a field whose object may be a function or a primitive, as one of type `object`, is held as a union; each property of the shape has the types it has in all of them, so a type admits the shape when it admits one; a class has a shape of its own |
| Numbering of a union's members | by representation, in the order of `Repr` |

Object types are structural, so a value can have more fields than the type it is read through, in another order. A type
admits the shapes that have its required properties with a kind of value (number, string, function, object…) each takes.
A read
is `Fixed` when every shape the type admits holds the field at one place, and `ByShape` otherwise: the lowering picks
the place by the shape id in the header. An optional field assigned through a type gets a place in every object that
type admits.
