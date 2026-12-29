// The exports of `rt:result` as its contracts declare them, for the programs of the suites until `std/result` exists.

export declare function ok(): Result<void, never>;
export declare function ok<T>(value: T): Result<T, never>;

export declare function err<E>(error: E): Result<never, E>;

export declare function some<T>(v: T): Option<T>;

export declare const none: None;

export type Result<T, E = Error> = Ok<T> | Err<E>;

interface ResultMethods<T, E> {
  isOk(): this is Ok<T>;
  isErr(): this is Err<E>;
  map<U>(f: (v: T) => U): Result<U, E>;
  mapErr<F>(f: (e: E) => F): Result<T, F>;
  andThen<U, F>(f: (v: T) => Result<U, F>): Result<U, E | F>;
  orElse<U, F>(f: (e: E) => Result<U, F>): Result<T | U, F>;
  unwrap(): T;
  unwrapOr(fallback: T): T;
  unwrapOrElse(f: (e: E) => T): T;
  expect(message: string): T;
  match<U>(arms: { ok: (v: T) => U; err: (e: E) => U }): U;
  toOption(): Option<T>;
}

export declare const Result: {
  try<T>(f: () => T): Result<T, Error>;
  fromPromise<T>(p: Promise<T>): Promise<Result<T, Error>>;
  all<T extends readonly Result<unknown, unknown>[]>(rs: T): Result<OkTypes<T>, ErrTypes<T>>;
};

export type Option<T> = Some<T> | None;

interface OptionMethods<T> {
  isSome(): this is Some<T>;
  isNone(): this is None;
  map<U>(f: (v: T) => U): Option<U>;
  andThen<U>(f: (v: T) => Option<U>): Option<U>;
  filter(pred: (v: T) => boolean): Option<T>;
  unwrap(): T;
  unwrapOr(fallback: T): T;
  okOr<E>(e: E): Result<T, E>;
  toNullable(): T | undefined;
}

export declare const Option: {
  from<T>(v: T | null | undefined): Option<T>;
};

// What the contracts name and do not declare.

export interface Ok<T> extends ResultMethods<T, never> { readonly ok: true; readonly value: T }
export interface Err<E> extends ResultMethods<never, E> { readonly ok: false; readonly error: E }
export interface Some<T> extends OptionMethods<T> { readonly some: true; readonly value: T }
export interface None extends OptionMethods<never> { readonly some: false }
type OkType<R> = R extends Ok<infer V> ? V : never;
type ErrType<R> = R extends Err<infer E> ? E : never;
type OkTypes<T extends readonly Result<unknown, unknown>[]> = { [K in keyof T]: OkType<T[K]> };
type ErrTypes<T extends readonly Result<unknown, unknown>[]> = ErrType<T[number]>;
