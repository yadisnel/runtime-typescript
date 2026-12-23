declare function update(f: (v: number | undefined) => number): number;
declare function make<T>(first: T, f: (v: T | undefined) => T): T;
declare const maybe: number | undefined;

export const plain = update((n = 0) => n + 1);
export const generic = make(1, (n = 0) => n + 1);
export const nothing = update((n) => n + 1);
export const other = update((n = maybe) => n + 1);
export const text = update((n = "") => 1);
declare function read(f: (v: { a: number } | undefined) => number): number;
export const pattern = read(({ a } = { a: 1 }) => a);
export const early = read(({ a }) => a);
export const kept: (v?: number) => number = (n = 1) => n;
export const nullable: (v: number | null | undefined) => number = (n = 1) => n;
