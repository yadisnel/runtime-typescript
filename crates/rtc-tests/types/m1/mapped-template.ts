// The template of a mapped type is checked when its keys are those of a type parameter.
type Results<T> = { [K in keyof T]: ReturnType<string> };
type Missing<T> = { [K in keyof T]: Nope };
type Twice<T> = { [K in keyof T]?: Partial<T, T> };
type Boxed<T> = { readonly [K in keyof T]: { value: T[K]; key: K } };
type Calls<T> = { [K in keyof T]: T[K] extends (...given: never[]) => infer R ? R : never };
type Wrong<T, U> = { [K in keyof T]: U[K] };
type Both<T, U> = { [K in keyof T & keyof U]: [T[K], U[K]] };
type Named<T extends { id: string }> = { [K in keyof T]: T["id"] };
export type { Results, Missing, Twice, Boxed, Calls, Wrong, Both, Named };
type Narrowed<A> = (A extends string ? A : never) | { [K in keyof A]: Narrowed<A[K]> };
export type { Narrowed };
