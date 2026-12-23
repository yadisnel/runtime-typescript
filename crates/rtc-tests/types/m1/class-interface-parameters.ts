// A class and an interface of one name declare the same type parameters.
class Shelf<T extends string> { item?: T; } interface Shelf<T extends number> { other?: T; }
interface Crate<U> { other?: U; } class Crate<T> { item?: T; }
class Same<T extends string> { item?: T; } interface Same<T extends string> { other?: T; }
class Plain { item = 1; } interface Plain<T> { other?: T; }
export { Shelf, Crate, Same, Plain };
