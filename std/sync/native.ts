// What `rt:sync` asks of the compiler (030). No program imports this file.

/** The same value, of a type that the caller has proved. */
export declare function retyped<T, U>(value: T): U;
/** The low bits of `value`, as many as a `T` has. */
export declare function wrapped<S, T>(value: S): T;
/** The element at `place`, which is one of them. */
export declare function elementAt<T>(values: readonly T[], place: number): T;
/** The names of the enumerable properties of a value, in order. */
export declare function keysOf<Self>(value: Self): string[];
/** Their values, in the same order. */
export declare function valuesOf<Self, Held>(value: Self): Held[];
/** The object of the union `Made` whose `key` is `key`, with `value`, which is of the type that its `value` has. */
export declare function branchOf<Made, Value>(key: string, value: Value): Made;
/** Lets `task` run without anyone waiting for it: it settles another promise with its errors and never rejects. */
export declare function detached(task: Promise<void>): void;
