// What `await`, a `return` of an async function and `for await` take from a value with a `then` method.
interface Two { then(ok: (v: number) => void): void; then(ok: (v: string) => void, bad: () => void): void }
interface Maybe { then?: (ok: (v: number) => void) => void }
interface Loop { then(ok: (v: Loop) => void): void }
interface Nested { then(ok: (v: Promise<number>) => void): void }
interface NoCallback { then(): void }
interface NotFunction { then(x: number): void }
interface Nullable { then(ok?: ((v: number) => void) | null): void }
interface Empty { then(ok: () => void): void }
interface Overloaded { then(ok: { (v: number): void; (v: string): void }): void }
class Own { then<R>(ok: (v: this) => R): Promise<R> { return Promise.resolve(ok(this)); } }
declare const two: Two, maybe: Maybe, loop: Loop, nested: Nested, none: NoCallback, not: NotFunction, nullable: Nullable, empty: Empty, over: Overloaded, either: Two | string;
export async function all(): Promise<void> {
  const a: null = await two;
  const b: null = await maybe;
  const c: null = await loop;
  const d: null = await nested;
  const e: null = await none;
  const f: null = await not;
  const g: null = await nullable;
  const h: null = await empty;
  const i: null = await over;
  const k: null = await either;
  const l: null = await new Own();
}
export async function r1(): Promise<number> { return nullable; }
export async function r2(): Promise<string> { return nullable; }
export const r3 = async () => nullable;
export const r4: null = r3;
export const r5: null = Promise.resolve(nullable).then((v) => v);
export function cond(): void { if (nullable) {} }
for await (const x of [nullable]) { const y: null = x; }
export async function r6(): Promise<number> { return maybe; }
export async function r7(): Promise<void> { return none; }
interface Late { then?: number }
declare const late: Late, choice: Nullable | Promise<string>;
export async function r8(): Promise<void> { const y: null = await late; const z: null = await choice; }
class Rows<Row> { then<R>(ok: (rows: Row[]) => R): Promise<R> { return Promise.resolve(ok([])); } }
export async function r9(): Promise<void> { const y: null = await new Rows<number>(); }
export {};
interface Narrow { then(ok: (v: string | number) => void): void; then(ok: (v: string) => void, bad: () => void): void }
interface Wide { then(ok: (v: string) => void): void; then(ok: (v: string | number) => void, bad: () => void): void }
interface Objects { then(ok: (v: { a: number }) => void): void; then(ok: (v: { b: string }) => void, bad: () => void): void }
declare const narrow: Narrow, wide: Wide, objects: Objects;
export async function r10(): Promise<void> { const y: null = await narrow; const z: null = await wide; const o: null = await objects; }
