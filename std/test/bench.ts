// Benchmarks (055 FR-009): how long a function takes, measured many times. `rt bench` makes the statistics of the times.

import type { Duration } from "rt:time";

import { testTime } from "./native.ts";

/** The time that a benchmark runs before it is measured, and while it is, when nobody says it: in nanoseconds. */
const USUAL_WARMUP = 500_000_000;
const USUAL_TIME = 2_000_000_000;
/** How many times a benchmark is measured. */
const SAMPLES = 100;

/** How long a benchmark runs. */
export interface BenchOptions {
  /** How long the function runs before it is measured. */
  warmup?: Duration;
  /** How long it is measured. */
  time?: Duration;
}

/** What it gives is of no use, but for a promise, which is awaited. */
type Body = () => unknown;

/** The times of one call of `iter`: the nanoseconds of each run of a batch, by how many calls it has. */
interface Measure {
  readonly batch: number;
  readonly nanos: readonly number[];
}

export interface Bench {
  readonly name: string;
  readonly body: (b: Bencher) => void | Promise<void>;
  /** In nanoseconds. */
  readonly warmup: number;
  readonly time: number;
}

const files = new Map<string, Bench[]>();
let open: Bench[] = [];

/** The benchmarks that register from now on are of the file of this path. */
export function openBenches(path: string): void {
  open = [];
  files.set(path, open);
}

export function benchesOf(path: string): readonly Bench[] {
  return files.get(path) ?? [];
}

/** Runs `f` `count` times and gives the nanoseconds that they take. */
async function timed(f: Body, count: number): Promise<number> {
  const start = testTime();
  let left = count;
  while (left > 0) {
    left -= 1;
    const ending = f();
    if (ending instanceof Promise) {
      await ending;
    }
  }
  return testTime() - start;
}

/**
 * What a benchmark measures with.
 * @example
 * ```ts
 * bench("a sort", async (b: Bencher) => {
 *   const numbers = [3, 1, 2];
 *   await b.iter(() => {
 *     numbers.toSorted((x, y) => x - y);
 *   });
 * });
 * ```
 */
export class Bencher {
  readonly #measures: Measure[] = [];
  readonly #warmup: number;
  readonly #time: number;

  constructor(warmup: number, time: number) {
    this.#warmup = warmup;
    this.#time = time;
  }

  /** Measures `f`: what is before and after this call in the benchmark is not measured. */
  async iter(f: Body): Promise<void> {
    let count = 0;
    let spent = 0;
    // Each turn runs twice as many calls, so that reading the clock is a small part of the time.
    for (let calls = 1; spent < this.#warmup || count === 0; calls *= 2) {
      spent += await timed(f, calls);
      count += calls;
    }
    const batch = Math.max(Math.floor(this.#time / SAMPLES / Math.max(spent / count, 1)), 1);
    const nanos: number[] = [];
    while (nanos.length < SAMPLES) {
      nanos.push(await timed(f, batch));
    }
    this.#measures.push({ batch, nanos });
  }

  get measures(): readonly Measure[] {
    return this.#measures;
  }
}

/**
 * Registers a benchmark, which calls `iter` of what it is given.
 * @example
 * ```ts
 * import { Bencher } from "rt:test";
 * bench("join", async (b: Bencher) => {
 *   await b.iter(() => {
 *     ["a", "b", "c"].join(",");
 *   });
 * });
 * ```
 */
export function bench(
  name: string,
  f: (b: Bencher) => void | Promise<void>,
  options: BenchOptions = {},
): void {
  const warmup = options.warmup === undefined ? USUAL_WARMUP : Number(options.warmup.totalNanos);
  const time = options.time === undefined ? USUAL_TIME : Number(options.time.totalNanos);
  open.push({ name, body: f, warmup, time });
}

/** Runs a benchmark and gives what it measured. */
export async function measured(one: Bench): Promise<readonly Measure[]> {
  const bencher = new Bencher(one.warmup, one.time);
  await one.body(bencher);
  if (bencher.measures.length === 0) {
    throw new Error("the benchmark measured nothing: call b.iter() and await it");
  }
  return bencher.measures;
}
