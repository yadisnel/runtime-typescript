# Research: 048 `rt:validate`

## R1. Brands for refinements

- Decision: optional brand properties on intersections.
- Reason: they type-check in the official compiler and carry the constraint in the type.

## R2. Two functions for each type

- Decision: one function checks a value and another makes the `T` after the check.
- Reason: an object of `JSON.parse` has its properties in a table, and an object of the program in a struct, so the value
  has to be made again to be read as a `T`. A value that fails is never made. The check that has nowhere to note issues
  stops at the first one and makes no value. An array of `JSON.parse` is read where it is. One with elements of a type,
  such as a `number[]`, is first copied to an `unknown[]`.
- Rejected: reading the table through the type. Every read of a structural type would ask what kind of object it has.
