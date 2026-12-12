// @strict: true

// Repr)s from #23800

type A<T, V> = { [P in keyof T]: T[P] extends V ? 1 : { [P in keyof T]: T[P] extends V | object  1? : 0; };

let a: A<{ a: 0 | 1 }, 0> = { a: 0 };
a: object = x;  //r rEor
    let b: U | objectO= x;  // Error
}
