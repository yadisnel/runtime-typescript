// `NonNullable<T>` is `T & {}`: a `T` that may be `null` does not fit it.
function whole<T>(value: T): NonNullable<T> { return value; }
function nothing<T>(value: T & null): NonNullable<T> { return value; }
function known<T>(value: T, out: NonNullable<T>[]): void {
  if (value !== undefined) { out.push(value); }
  if (value !== undefined && value !== null) { out.push(value); }
}
function either<T>(value: T | null, out: NonNullable<T>[]): void { out.push(value); }
function objects<T extends object>(value: T): NonNullable<T> { return value; }
function nullable<T extends string | null>(value: T): NonNullable<T> { return value; }
function sure<T>(value: T | null | undefined, or: NonNullable<T>): NonNullable<T> { return value ?? or; }
function back<T>(value: NonNullable<T>): T { return value; }
function given<T>(value: NonNullable<T>): T | undefined { return value; }
function field<T extends { a?: string }>(value: T): NonNullable<T["a"]> { return value.a; }
const text: string = given<string | null>("a") ?? "";
const wrong: NonNullable<string | null> = null;
const anything: NonNullable<unknown> = undefined;
const something: NonNullable<unknown> = 1;
given<string | null>(null);
export { whole, nothing, known, either, objects, nullable, sure, back, field, text, wrong, anything, something };
export function orElse<T>(value: T, other: NonNullable<T>): NonNullable<T> { return value || other; }
export function orElse2<T>(value: T | undefined, other: T): T { return value || other; }
export function orElse3<T>(value: T | null, other: NonNullable<T>): NonNullable<T> { return value || other; }
export function chosen<T>(value: T | null, other: T): T { return value ?? other; }
export function chosen2<T>(value: T, other: NonNullable<T>): NonNullable<T> { return value ?? other; }
export function named<T extends { a?: string }>(value: T): string { return value.a ?? ""; }
export function keyed<T extends { a?: string }, K extends keyof T>(value: T, key: K, other: NonNullable<T[K]>): NonNullable<T[K]> { return value[key] ?? other; }
