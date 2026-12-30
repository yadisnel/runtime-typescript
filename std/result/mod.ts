// `rt:result` (029): a value or the error that took its place, and a value that may not be there. Each case is a class,
// so a call of a method goes to the code of its case.
import { listOf, retyped, textOf } from "./native.ts";

/** What `Result` has in its two cases (`contracts/api-rt-result.md`). */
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

/** What `Option` has in its two cases. */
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

/** A value, or the error that there is in its place. The value `Result` has functions that make them. */
export type Result<T, E = Error> = Ok<T> | Err<E>;

/** A value, or nothing. The value `Option` has a function that makes one. */
export type Option<T> = Some<T> | None;

type OkType<R> = R extends Ok<infer T> ? T : never;
type ErrType<R> = R extends Err<infer E> ? E : never;
/** The values of a list of results: a tuple for a tuple. */
type OkTypes<T extends readonly Result<unknown, unknown>[]> = { [K in keyof T]: OkType<T[K]> };
/** Any of their errors. */
type ErrTypes<T extends readonly Result<unknown, unknown>[]> = ErrType<T[number]>;

/** The `TypeError` of a value that is not there. */
function missing(message: string, cause?: Error): TypeError {
  const error = new TypeError(message, cause === undefined ? {} : { cause });
  error.code = "ERR_UNWRAP";
  return error;
}

/** An error as the cause of another: itself, or an `Error` with its text. */
function causeOf<E>(error: E): Error {
  return error instanceof Error ? error : new Error(textOf(error));
}

/**
 * A `Result` that went well.
 * @example
 * ```ts
 * const read = new Ok(4);
 * console.log(read.map((value) => value * 2).unwrap()); // 8
 * ```
 */
export class Ok<T> implements ResultMethods<T, never> {
  readonly ok = true;
  readonly value: T;

  constructor(value: T) {
    this.value = value;
  }

  isOk(): this is Ok<T> {
    return true;
  }

  isErr(): this is Err<never> {
    return false;
  }

  map<U>(f: (v: T) => U): Ok<U> {
    return new Ok(f(this.value));
  }

  mapErr<F>(_f: (e: never) => F): Ok<T> {
    return this;
  }

  andThen<U, F>(f: (v: T) => Result<U, F>): Result<U, F> {
    return f(this.value);
  }

  orElse<U, F>(_f: (e: never) => Result<U, F>): Ok<T> {
    return this;
  }

  unwrap(): T {
    return this.value;
  }

  unwrapOr(_fallback: T): T {
    return this.value;
  }

  unwrapOrElse(_f: (e: never) => T): T {
    return this.value;
  }

  expect(_message: string): T {
    return this.value;
  }

  match<U>(arms: { ok: (v: T) => U; err: (e: never) => U }): U {
    return arms.ok(this.value);
  }

  toOption(): Option<T> {
    return new Some(this.value);
  }
}

/**
 * A `Result` that failed.
 * @example
 * ```ts
 * const failed = new Err("no file");
 * console.log(failed.unwrapOr("nothing")); // nothing
 * ```
 */
export class Err<E> implements ResultMethods<never, E> {
  readonly ok = false;
  readonly error: E;

  constructor(error: E) {
    this.error = error;
  }

  isOk(): this is Ok<never> {
    return false;
  }

  isErr(): this is Err<E> {
    return true;
  }

  map<U>(_f: (v: never) => U): Err<E> {
    return this;
  }

  mapErr<F>(f: (e: E) => F): Err<F> {
    return new Err(f(this.error));
  }

  andThen<U, F>(_f: (v: never) => Result<U, F>): Err<E> {
    return this;
  }

  orElse<U, F>(f: (e: E) => Result<U, F>): Result<U, F> {
    return f(this.error);
  }

  unwrap(): never {
    if (this.error instanceof Error) {
      throw this.error;
    }
    throw missing("The result is an error", causeOf(this.error));
  }

  unwrapOr<T>(fallback: T): T {
    return fallback;
  }

  unwrapOrElse<T>(f: (e: E) => T): T {
    return f(this.error);
  }

  expect(message: string): never {
    throw missing(message, causeOf(this.error));
  }

  match<U>(arms: { ok: (v: never) => U; err: (e: E) => U }): U {
    return arms.err(this.error);
  }

  toOption(): Option<never> {
    return none;
  }
}

/**
 * An `Option` with a value.
 * @example
 * ```ts
 * const name = new Some("Ada");
 * console.log(name.map((text) => text.length).unwrap()); // 3
 * ```
 */
export class Some<T> implements OptionMethods<T> {
  readonly some = true;
  readonly value: T;

  constructor(value: T) {
    this.value = value;
  }

  isSome(): this is Some<T> {
    return true;
  }

  isNone(): this is None {
    return false;
  }

  map<U>(f: (v: T) => U): Option<U> {
    return new Some(f(this.value));
  }

  andThen<U>(f: (v: T) => Option<U>): Option<U> {
    return f(this.value);
  }

  filter(pred: (v: T) => boolean): Option<T> {
    return pred(this.value) ? this : none;
  }

  unwrap(): T {
    return this.value;
  }

  unwrapOr(_fallback: T): T {
    return this.value;
  }

  okOr<E>(_e: E): Result<T, E> {
    return new Ok(this.value);
  }

  toNullable(): T | undefined {
    return this.value;
  }
}

/**
 * An `Option` without a value.
 * @example
 * ```ts
 * const nobody: Option<string> = new None();
 * console.log(nobody.unwrapOr("nobody")); // nobody
 * ```
 */
export class None implements OptionMethods<never> {
  readonly some = false;

  isSome(): this is Some<never> {
    return false;
  }

  isNone(): this is None {
    return true;
  }

  map<U>(_f: (v: never) => U): Option<U> {
    return this;
  }

  andThen<U>(_f: (v: never) => Option<U>): Option<U> {
    return this;
  }

  filter(_pred: (v: never) => boolean): Option<never> {
    return this;
  }

  unwrap(): never {
    throw missing("The option is none");
  }

  unwrapOr<T>(fallback: T): T {
    return fallback;
  }

  okOr<E>(e: E): Result<never, E> {
    return new Err(e);
  }

  toNullable(): undefined {
    return undefined;
  }
}

/**
 * The `Option` without a value.
 * @example
 * ```ts
 * const nobody: Option<string> = none;
 * console.log(nobody.unwrapOr("anonymous")); // anonymous
 * ```
 */
export const none: None = new None();

/**
 * A `Result` of something that went well, with its value if it has one.
 * @example
 * ```ts
 * function half(n: number): Result<number, string> {
 *   return n % 2 === 0 ? ok(n / 2) : err("odd");
 * }
 * console.log(half(4).unwrapOr(0)); // 2
 * ```
 */
export function ok(): Result<void, never>;
export function ok<T>(value: T): Result<T, never>;
export function ok<T>(value?: T): Result<T, never> {
  return new Ok(retyped<T | undefined, T>(value));
}

/**
 * A `Result` of something that failed, with its error.
 * @example
 * ```ts
 * const failed: Result<number, string> = err("not found");
 * console.log(failed.isErr()); // true
 * console.log(failed.unwrapOr(0)); // 0
 * ```
 */
export function err<E>(error: E): Result<never, E> {
  return new Err(error);
}

/**
 * An `Option` with a value.
 * @example
 * ```ts
 * const name: Option<string> = some("Ada");
 * console.log(name.map((text) => text.length).unwrapOr(0)); // 3
 * ```
 */
export function some<T>(v: T): Option<T> {
  return new Some(v);
}

/** The functions of the value `Result`. */
export const Result = class {
  static try<T>(f: () => T): Result<T, Error> {
    try {
      return new Ok(f());
    } catch (error) {
      return new Err(causeOf(error));
    }
  }

  static async fromPromise<T>(p: Promise<T>): Promise<Result<T, Error>> {
    try {
      return new Ok(await p);
    } catch (error) {
      return new Err(causeOf(error));
    }
  }

  /** The values of all the results, or the first error. */
  static all<T extends readonly Result<unknown, unknown>[]>(rs: T): Result<
    OkTypes<T>,
    ErrTypes<T>
  > {
    const values: OkType<T[number]>[] = [];
    for (const given of rs) {
      const result = retyped<T[number], Result<OkType<T[number]>, ErrTypes<T>>>(given);
      if (!result.ok) {
        return result;
      }
      values.push(result.value);
    }
    return new Ok(listOf<OkType<T[number]>, OkTypes<T>>(values));
  }
};

/** The functions of the value `Option`. */
export const Option = class {
  static from<T>(v: T | null | undefined): Option<T> {
    return v === null || v === undefined ? none : new Some(v);
  }
};
