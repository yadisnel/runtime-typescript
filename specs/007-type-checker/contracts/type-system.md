# Contract: type constructs the checker supports

| Construct | Notes |
| --- | --- |
| Primitives, literal types, `void`, `never`, `unknown` | `any` is rejected by 003 after checking |
| Object types, interfaces, extension, merging of interface declarations | |
| Optional and readonly members, method and property signatures | |
| Arrays, readonly arrays, tuples with optional, rest and named elements | |
| Unions, intersections, discriminated unions | |
| Generics with constraints, defaults, `const` type parameters, variance annotations | |
| `keyof`, indexed access types, `typeof` in type position | |
| Mapped types with `as` clauses and modifiers | |
| Conditional types with `infer`, distributive conditional types | |
| Template literal types and the intrinsic string manipulation types | |
| Classes: fields, methods, accessors, constructors, parameter properties, `abstract`, `implements`, `override`, visibility, `static`, index of class constructor types | |
| Functions: overloads, `this` parameters, rest parameters, type predicates, assertion signatures | |
| Enums, `const` enums | |
| `satisfies`, `as const`, type assertions | Downcasts become checked casts (003) |
| Control-flow narrowing and definite assignment | |
| Utility types of the standard declarations | `Partial`, `Required`, `Readonly`, `Pick`, `Omit`, `Record`, `Exclude`, `Extract`, `NonNullable`, `ReturnType`, `Parameters`, `ConstructorParameters`, `InstanceType`, `Awaited`, `ThisType`, `Uppercase`, `Lowercase`, `Capitalize`, `Uncapitalize`, `NoInfer` |
| JSX element types | With `rt:ui` (042) |
| Decorator context types | Standard decorators |
