// What a test expects of a value.

import { Bytes, BytesMut } from "rt:bytes";
import { BinaryHeap, BTreeMap, Deque, HashMap, HashSet, Vec } from "rt:collections";

import { TypedArray } from "../lang/typed_array.ts";
import { areEqual, entriesOf, type Mode } from "./equal.ts";
import { ExpectationError } from "./errors.ts";
import { noteSnapshot } from "./report.ts";
import { diff, shown } from "./shown.ts";

/** The decimals that `toBeCloseTo` looks at when nobody says it. */
const USUAL_DIGITS = 2;

/** The type of the fields that `toMatchObject` looks at. */
export type Part<T> = T extends readonly unknown[]
  ? T
  : T extends object
  ? { readonly [K in keyof T]?: Part<T[K]> }
  : T;

/** What a function threw, if it did. */
type Thrown = { readonly error: unknown } | null;

function thrownBy(f: () => unknown): Thrown {
  try {
    f();
    return null;
  } catch (error) {
    return { error };
  }
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * A value of a test, and what can be asked of it.
 * @example
 * ```ts
 * test("a text", () => {
 *   expect("hello").toMatch(/^h/);
 *   expect("hello").not.toBe("bye");
 * });
 * ```
 */
export class Expectation<T> {
  readonly #value: T;
  readonly #isNot: boolean;

  constructor(value: T, isNot: boolean = false) {
    this.#value = value;
    this.#isNot = isNot;
  }

  /** The same with every question the other way round. */
  get not(): Expectation<T> {
    return new Expectation(this.#value, !this.#isNot);
  }

  /** It is the same value: the same object, or a primitive that is equal. */
  toBe(expected: T): void {
    this.#ask(Object.is(this.#value, expected), "be", expected);
  }

  /** It has the same inside; a field that is `undefined` is as one that is missing. */
  toEqual(expected: T): void {
    this.#compare(expected, "equal", "equal");
  }

  /** It has the same inside, with the fields that are `undefined`. */
  toStrictEqual(expected: T): void {
    this.#compare(expected, "strict", "strictly equal");
  }

  /** It has the fields given, and maybe others. */
  toMatchObject(expected: Part<T>): void {
    this.#compare(expected, "partial", "match");
  }

  toBeNull(): void {
    this.#ask(this.#value === null, "be", null);
  }

  toBeUndefined(): void {
    this.#ask(this.#value === undefined, "be", undefined);
  }

  toBeDefined(): void {
    this.#say(this.#value !== undefined, "be defined");
  }

  toBeTruthy(): void {
    this.#say(isTruthy(this.#value), "be truthy");
  }

  toBeFalsy(): void {
    this.#say(!isTruthy(this.#value), "be falsy");
  }

  toBeGreaterThan(limit: number | bigint): void {
    this.#say(this.#order(limit) > 0, `be greater than ${limit}`);
  }

  toBeGreaterThanOrEqual(limit: number | bigint): void {
    this.#say(this.#order(limit) >= 0, `be ${limit} or greater`);
  }

  toBeLessThan(limit: number | bigint): void {
    this.#say(this.#order(limit) < 0, `be less than ${limit}`);
  }

  toBeLessThanOrEqual(limit: number | bigint): void {
    this.#say(this.#order(limit) <= 0, `be ${limit} or less`);
  }

  /** It is a number that differs from another in less than half of the last of `digits` decimals. */
  toBeCloseTo(expected: number, digits: number = USUAL_DIGITS): void {
    const value: unknown = this.#value;
    if (typeof value !== "number") {
      throw notAsked("a number", value);
    }
    const isClose = Object.is(value, expected) || Math.abs(value - expected) < 10 ** -digits / 2;
    this.#say(isClose, `be within ${digits} decimals of ${expected}`);
  }

  /** It is a text with another inside, or a collection with an item that is equal. */
  toContain(item: unknown): void {
    this.#say(this.#contains(item), `contain ${shown(item)}`);
  }

  /** It is a text or a list of that length, or a collection of that size. */
  toHaveLength(length: number): void {
    const size = sizeOf(this.#value);
    if (size === null) {
      throw notAsked("a value with a length", this.#value);
    }
    this.#say(size === length, `have the length ${length}`, `, whose length is ${size},`);
  }

  /** It is a text that has another one inside, or that matches a pattern. */
  toMatch(pattern: RegExp | string): void {
    const value: unknown = this.#value;
    if (typeof value !== "string") {
      throw notAsked("a text", value);
    }
    const matches = typeof pattern === "string"
      ? value.includes(pattern)
      : value.search(pattern) >= 0;
    this.#say(matches, `match ${String(pattern)}`);
  }

  /** It is a function that throws, an error with that message when one is given. */
  toThrow(this: Expectation<() => unknown>, message?: string | RegExp): void {
    checkThrown(thrownBy(this.#value), message, this.#isNot);
  }

  /** It is a function that throws an error with that `code`. */
  toThrowCode(this: Expectation<() => unknown>, code: string): void {
    checkCode(thrownBy(this.#value), code, this.#isNot);
  }

  /** It is the text that the snapshot of that name has, or of the place of this call in the test. */
  toMatchSnapshot(name?: string): void {
    if (this.#isNot) {
      throw new ExpectationError("a snapshot cannot be denied");
    }
    const value: unknown = this.#value;
    noteSnapshot(name, typeof value === "string" ? value : shown(value));
  }

  /** What is asked of the value of a promise. */
  get resolves(): AsyncExpectation<Awaited<T>> {
    const value = this.#value;
    return new AsyncExpectation(async () => new Expectation(await value, this.#isNot));
  }

  /** What is asked of the reason that a promise is rejected with. */
  get rejects(): RejectedExpectation {
    const value = this.#value;
    return new RejectedExpectation(
      async () => {
        try {
          await value;
          return null;
        } catch (error) {
          return { error };
        }
      },
      this.#isNot,
    );
  }

  #compare(expected: unknown, mode: Mode, verb: string): void {
    const is = areEqual(this.#value, expected, mode);
    if (is === this.#isNot) {
      const text = this.#isNot ? shown(this.#value) : diff(shown(expected), shown(this.#value));
      throw new ExpectationError(
        `expected the value ${this.#isNot ? "not " : ""}to ${verb}:\n${text}`,
      );
    }
  }

  #ask(is: boolean, verb: string, expected: unknown): void {
    if (is === this.#isNot) {
      const [left, right] = [shown(expected), shown(this.#value)];
      const isSame = left === right;
      const note = !this.#isNot && isSame
        ? "\nThe value is another one with the same inside; `toEqual` compares it."
        : "";
      const text = isSame ? left : diff(left, right);
      throw new ExpectationError(
        `expected the value ${this.#isNot ? "not " : ""}to ${verb}:\n${text}${note}`,
      );
    }
  }

  #say(is: boolean, what: string, note: string = ""): void {
    if (is === this.#isNot) {
      throw new ExpectationError(
        `expected ${shown(this.#value)}${note} ${this.#isNot ? "not " : ""}to ${what}`,
      );
    }
  }

  /** Less than 0, 0 or more than 0, as the value is before the limit, at it or after it. */
  #order(limit: number | bigint): number {
    const value: unknown = this.#value;
    if (typeof value !== "number" && typeof value !== "bigint") {
      throw notAsked("a number", value);
    }
    if (value < limit) {
      return -1;
    }
    // A NaN is not in any order.
    return value > limit ? 1 : value >= limit ? 0 : Number.NaN;
  }

  #contains(item: unknown): boolean {
    const value: unknown = this.#value;
    if (typeof value === "string") {
      return typeof item === "string" && value.includes(item);
    }
    if (Array.isArray(value)) {
      return value.some((held: unknown) => areEqual(held, item, "equal"));
    }
    if (value instanceof TypedArray) {
      return value.some((held: unknown) => areEqual(held, item, "equal"));
    }
    const held = typeof value === "object" && value !== null ? entriesOf(value) : null;
    if (held !== null && !held.hasKeys) {
      return held.entries.some(([, one]) => areEqual(one, item, "equal"));
    }
    throw notAsked("a text, a list or a set", value);
  }
}

/** The error of a question that has no answer for a value, neither with `not`. */
function notAsked(expected: string, value: unknown): ExpectationError {
  return new ExpectationError(`expected ${expected}, received ${shown(value)}`);
}

function isTruthy(value: unknown): boolean {
  return Boolean(value);
}

function sizeOf(value: unknown): number | null {
  if (typeof value === "string" || Array.isArray(value) || value instanceof TypedArray) {
    return value.length;
  }
  if (
    value instanceof Bytes ||
    value instanceof BytesMut ||
    value instanceof Vec ||
    value instanceof Deque ||
    value instanceof BinaryHeap
  ) {
    return Number(value.length);
  }
  const isCollection =
    value instanceof Map ||
    value instanceof Set ||
    value instanceof HashMap ||
    value instanceof HashSet ||
    value instanceof BTreeMap;
  return isCollection ? Number(value.size) : null;
}

function checkThrown(thrown: Thrown, message: string | RegExp | undefined, isNot: boolean): void {
  const text = thrown === null ? null : messageOf(thrown.error);
  const isIt =
    text !== null &&
    (
      message === undefined ||
      (typeof message === "string" ? text.includes(message) : text.search(message) >= 0)
    );
  if (isIt === isNot) {
    const what = message === undefined ? "" : ` ${String(message)}`;
    const but = text === null ? "nothing was thrown" : `it threw: ${text}`;
    throw new ExpectationError(
      `expected ${isNot ? "nothing to be thrown" : `an error${what}`}, and ${but}`,
    );
  }
}

function checkCode(thrown: Thrown, code: string, isNot: boolean): void {
  const error = thrown?.error;
  const given = error instanceof Error ? error.code : undefined;
  if ((given === code) === isNot) {
    const but = thrown === null
      ? "nothing was thrown"
      : `its code is ${given ?? "missing"}: ${messageOf(error)}`;
    throw new ExpectationError(
      `expected ${isNot ? "no error" : "an error"} with the code ${code}, and ${but}`,
    );
  }
}

/**
 * The questions about a value that is not there yet. Each one gives a promise, which the test awaits.
 * @example
 * ```ts
 * test("what a promise gives", async () => {
 *   await expect(Promise.resolve(3)).resolves.toBe(3);
 * });
 * ```
 */
export class AsyncExpectation<T> {
  readonly #settled: () => Promise<Expectation<T>>;

  constructor(settled: () => Promise<Expectation<T>>) {
    this.#settled = settled;
  }

  async toBe(expected: T): Promise<void> {
    (await this.#settled()).toBe(expected);
  }

  async toEqual(expected: T): Promise<void> {
    (await this.#settled()).toEqual(expected);
  }

  async toStrictEqual(expected: T): Promise<void> {
    (await this.#settled()).toStrictEqual(expected);
  }

  async toMatchObject(expected: Part<T>): Promise<void> {
    (await this.#settled()).toMatchObject(expected);
  }

  async toBeUndefined(): Promise<void> {
    (await this.#settled()).toBeUndefined();
  }

  async toBeDefined(): Promise<void> {
    (await this.#settled()).toBeDefined();
  }
}

/**
 * The questions about the reason of a promise that is rejected.
 * @example
 * ```ts
 * test("why a promise fails", async () => {
 *   await expect(Promise.reject(new Error("no user"))).rejects.toThrow("no user");
 * });
 * ```
 */
export class RejectedExpectation {
  readonly #settled: () => Promise<Thrown>;
  readonly #isNot: boolean;

  constructor(settled: () => Promise<Thrown>, isNot: boolean) {
    this.#settled = settled;
    this.#isNot = isNot;
  }

  /** The reason is an error, with that message when one is given. */
  async toThrow(message?: string | RegExp): Promise<void> {
    checkThrown(await this.#settled(), message, this.#isNot);
  }

  /** The reason is an error with that `code`. */
  async toThrowCode(code: string): Promise<void> {
    checkCode(await this.#settled(), code, this.#isNot);
  }
}

/**
 * Says what a value has to be; the test fails when it is not.
 * @example
 * ```ts
 * test("a sum", () => {
 *   expect(1 + 2).toBe(3);
 *   expect([1, 2]).toEqual([1, 2]);
 * });
 * ```
 */
export function expect<T>(value: T): Expectation<T> {
  return new Expectation(value);
}
