// The exports of `rt:test` as its contracts declare them, for the programs of the suites that have no `std`.

import type { HashMap } from "rt:collections";
import type { Duration, Timestamp } from "rt:time";

export declare function test(name: string, f: (t: TestContext) => void | Promise<void>, options?: { timeout?: Duration; retries?: i32; tags?: string[] }): void;

export declare function describe(name: string, f: () => void): void;

export declare function beforeAll(f: () => void | Promise<void>): void;

export declare function afterAll(f: () => void | Promise<void>): void;

export declare function beforeEach(f: (t: TestContext) => void | Promise<void>): void;

export declare function afterEach(f: (t: TestContext) => void | Promise<void>): void;

export declare function expect<T>(value: T): Expectation<T>;

export declare function mockClock(start?: Timestamp): MockClock;

export declare function mockFetch(routes: HashMap<string, (req: Request) => Response | Promise<Response>>): MockFetch;

export declare function mockFn<A extends unknown[], R>(impl?: (...a: A) => R): MockFn<A, R>;

export declare function testServer(options?: { routes?: string; env?: HashMap<string, string>; database?: "memory" | "docker" }): Promise<TestServer>;

export declare function bench(name: string, f: (b: Bencher) => void | Promise<void>, options?: { warmup?: Duration; time?: Duration }): void;

export declare class Expectation<T> {
  toEqual(expected: T): void;
  toThrowCode(this: Expectation<() => unknown>, code: string): void;
  toMatchSnapshot(name?: string): void;
}

export declare class TestContext {
  skip(reason: string): never;
}

export declare class TestServer {
  fetch(path: string, init?: RequestInit): Promise<Response>;
  close(): Promise<void>;
}

// What the contracts name and do not declare.

export interface MockClock { advance(d: Duration): Promise<void>; set(t: Timestamp): Promise<void>; runAll(): Promise<void> }
export interface MockFetch { readonly calls: Request[]; restore(): void }
export interface MockFn<A extends unknown[], R> { readonly fn: (...a: A) => R; readonly calls: A[]; readonly returns: R[]; mockImplementation(impl: (...a: A) => R): void }
export interface Bencher { iter(f: () => void | Promise<void>): Promise<void> }
