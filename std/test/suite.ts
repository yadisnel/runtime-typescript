// The tests of a file, as `test`, `describe` and the hooks register them (055 FR-001).

import { Duration } from "rt:time";

import { skipped } from "./errors.ts";

/** The time of a test that says no other. */
const USUAL_TIMEOUT = 5000;

/**
 * What a test can ask about itself.
 * @example
 * ```ts
 * test("only when there is a server", (context) => {
 *   expect(context.name).toMatch("server");
 * });
 * ```
 */
export class TestContext {
  /** The name of the test, after those of its suites. */
  readonly name: string;
  readonly tags: readonly string[];

  constructor(name: string, tags: readonly string[]) {
    this.name = name;
    this.tags = tags;
  }

  /** Fails the test with `ERR_TEST_SKIP`: a test is fixed or deleted, and never left out. */
  skip(reason: string): never {
    throw skipped(reason);
  }
}

/** How long a test may take, how many times it is tried and its tags. */
export interface TestOptions {
  /** How long the test may take: 5 seconds when nobody says it. */
  timeout?: Duration;
  /** How many times more a test that fails is run. */
  retries?: i32;
  /** The words that `rt test --tags` chooses by. */
  tags?: string[];
}

/** What runs once before or after the tests of a file or of a group. */
export type Hook = () => void | Promise<void>;
/** What a test runs, and what runs before or after each one. */
export type TestHook = (t: TestContext) => void | Promise<void>;

export interface Test {
  readonly name: string;
  readonly body: TestHook;
  /** In milliseconds. */
  readonly timeout: number;
  readonly retries: number;
  readonly tags: readonly string[];
}

/** A group of tests, with the groups inside of it. */
export class Suite {
  readonly name: string;
  readonly tests: Test[] = [];
  readonly suites: Suite[] = [];
  readonly beforeAll: Hook[] = [];
  readonly afterAll: Hook[] = [];
  readonly beforeEach: TestHook[] = [];
  readonly afterEach: TestHook[] = [];

  constructor(name: string) {
    this.name = name;
  }
}

/** The tests of each file, by its path. */
const files = new Map<string, Suite>();
/** The suite that `test` adds to, or `null` when the tests run already. */
let open: Suite | null = new Suite("");

/** What registers from now on is of the file of this path. */
export function openFile(path: string): void {
  open = new Suite("");
  files.set(path, open);
}

/** Ends the registration, and gives the tests of a file. */
export function closeFiles(path: string): Suite | undefined {
  open = null;
  return files.get(path);
}

function opened(what: string): Suite {
  if (open === null) {
    throw new Error(
      `${what} is called while a test runs; it goes at the top of the file or inside describe`,
    );
  }
  return open;
}

/**
 * Registers a test, which fails when `f` throws.
 * @example
 * ```ts
 * test("a sum", () => {
 *   expect(1 + 2).toBe(3);
 * });
 * ```
 */
export function test(name: string, f: TestHook, options: TestOptions = {}): void {
  const timeout = options.timeout?.totalMillis() ?? USUAL_TIMEOUT;
  const retries = Math.max(Number(options.retries ?? 0), 0);
  opened("test").tests.push({ name, body: f, timeout, retries, tags: options.tags ?? [] });
}

/**
 * Groups some tests under a name.
 * @example
 * ```ts
 * describe("a sum", () => {
 *   test("of two numbers", () => expect(1 + 2).toBe(3));
 * });
 * ```
 */
export function describe(name: string, f: () => void): void {
  const outer = opened("describe");
  const suite = new Suite(name);
  outer.suites.push(suite);
  open = suite;
  try {
    f();
  } finally {
    open = outer;
  }
}

/**
 * Runs `f` before the tests of a group.
 * @example
 * ```ts
 * describe("a list", () => {
 *   let items: string[] = [];
 *   beforeAll(() => {
 *     items = ["a"];
 *   });
 *   test("has one", () => expect(items).toHaveLength(1));
 * });
 * ```
 */
export function beforeAll(f: Hook): void {
  opened("beforeAll").beforeAll.push(f);
}

/**
 * Runs `f` after the tests of a group.
 * @example
 * ```ts
 * describe("a list", () => {
 *   afterAll(() => console.log("the tests of the list are over"));
 *   test("is empty", () => expect([]).toHaveLength(0));
 * });
 * ```
 */
export function afterAll(f: Hook): void {
  opened("afterAll").afterAll.push(f);
}

/**
 * Runs `f` before each test of a group.
 * @example
 * ```ts
 * describe("a list", () => {
 *   let items: string[] = [];
 *   beforeEach(() => {
 *     items = [];
 *   });
 *   test("starts empty", () => expect(items).toHaveLength(0));
 * });
 * ```
 */
export function beforeEach(f: TestHook): void {
  opened("beforeEach").beforeEach.push(f);
}

/**
 * Runs `f` after each test of a group.
 * @example
 * ```ts
 * describe("a list", () => {
 *   afterEach(() => console.log("a test is over"));
 *   test("is empty", () => expect([]).toHaveLength(0));
 * });
 * ```
 */
export function afterEach(f: TestHook): void {
  opened("afterEach").afterEach.push(f);
}
