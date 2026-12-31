// `performance`: the clock, and the marks and measures of User Timing, which each core has apart.
import { performanceNow } from "./clock.ts";
import { DOMException } from "./dom_exception.ts";
import { EventTarget } from "./events.ts";

const MARK = "mark";
const MEASURE = "measure";

/** The time of a mark, and what goes with it. */
export interface PerformanceMarkOptions {
  detail?: unknown;
  startTime?: number;
}

/** Where a measure starts and ends, and what goes with it. */
export interface PerformanceMeasureOptions {
  detail?: unknown;
  duration?: number;
  end?: string | number;
  start?: string | number;
}

function invalid(message: string): TypeError {
  const error = new TypeError(message);
  error.code = "ERR_INVALID_ARG_VALUE";
  return error;
}

function timeOf(time: number): number {
  if (!Number.isFinite(time) || time < 0) {
    throw invalid(`${time} is not a time of 'performance'`);
  }
  return time;
}

/** A copy of the detail that a program gives, or `null`. */
function detailOf(given: unknown): unknown {
  return given === undefined || given === null ? null : structuredClone(given);
}

/**
 * A mark or a measure of `performance`.
 * @example
 * ```ts
 * performance.mark("start");
 * for (const entry of performance.getEntriesByName("start")) {
 *   console.log(entry.entryType);
 * }
 * ```
 */
export abstract class PerformanceEntry {
  constructor(
    readonly name: string,
    readonly entryType: string,
    readonly startTime: number,
    readonly duration: number,
  ) {}

  get [Symbol.toStringTag](): string {
    return "PerformanceEntry";
  }

  toJSON(): object {
    const { name, entryType, startTime, duration } = this;
    return { name, entryType, startTime, duration };
  }
}

/**
 * A moment with a name.
 * @example
 * ```ts
 * const mark = performance.mark("start");
 * console.log(mark.name); // start
 * ```
 */
export class PerformanceMark extends PerformanceEntry {
  readonly detail: unknown;

  constructor(markName: string, markOptions?: PerformanceMarkOptions) {
    super(markName, MARK, timeOf(markOptions?.startTime ?? performanceNow()), 0);
    this.detail = detailOf(markOptions?.detail);
  }

  override get [Symbol.toStringTag](): string {
    return "PerformanceMark";
  }

  override toJSON(): object {
    const { name, entryType, startTime, duration, detail } = this;
    return { name, entryType, startTime, duration, detail };
  }
}

/**
 * The time between two marks.
 * @example
 * ```ts
 * performance.mark("start");
 * const spent = performance.measure("load", "start");
 * console.log(spent.duration >= 0); // true
 * ```
 */
export class PerformanceMeasure extends PerformanceEntry {
  readonly detail: unknown;

  constructor(name: string, start: number, end: number, detail: unknown) {
    super(name, MEASURE, start, end - start);
    this.detail = detailOf(detail);
  }

  override get [Symbol.toStringTag](): string {
    return "PerformanceMeasure";
  }

  override toJSON(): object {
    const { name, entryType, startTime, duration, detail } = this;
    return { name, entryType, startTime, duration, detail };
  }
}

/**
 * The type of `performance`: a clock, and the marks and measures of a program.
 * @example
 * ```ts
 * console.log(performance.timeOrigin > 0); // true
 * ```
 */
export class Performance extends EventTarget {
  /** In the order of their start. */
  #entries: PerformanceEntry[] = [];
  /** Known when it is first read: a page of the build has no date. */
  #origin: number | undefined;

  get timeOrigin(): number {
    this.#origin ??= Date.now() - performanceNow();
    return this.#origin;
  }

  override get [Symbol.toStringTag](): string {
    return "Performance";
  }

  now(): number {
    return performanceNow();
  }

  mark(markName: string, markOptions?: PerformanceMarkOptions): PerformanceMark {
    const mark = new PerformanceMark(markName, markOptions);
    this.#add(mark);
    return mark;
  }

  /** Throws a `DOMException` named `SyntaxError` when there is no mark with one of the names. */
  measure(
    measureName: string,
    startOrMeasureOptions?: string | PerformanceMeasureOptions,
    endMark?: string,
  ): PerformanceMeasure {
    const options = typeof startOrMeasureOptions === "object" ? startOrMeasureOptions : undefined;
    const { detail, duration, end, start } = options ?? {};
    if (options !== undefined && (start ?? end ?? duration ?? detail) !== undefined) {
      if (endMark !== undefined) {
        throw invalid("A measure with options has no name of a second mark");
      }
      if (start === undefined && end === undefined) {
        throw invalid("The options of a measure have a start or an end");
      }
      if (start !== undefined && end !== undefined && duration !== undefined) {
        throw invalid("The options of a measure have no duration with a start and an end");
      }
    }
    const last = this.#lastOf(endMark ?? end, start, duration);
    const from = typeof startOrMeasureOptions === "string" ? startOrMeasureOptions : start;
    let first = 0;
    if (from !== undefined) {
      first = this.#timeOf(from);
    } else if (duration !== undefined) {
      first = last - timeOf(duration);
    }
    const measure = new PerformanceMeasure(measureName, first, last, detail);
    this.#add(measure);
    return measure;
  }

  getEntries(): PerformanceEntry[] {
    return [...this.#entries];
  }

  getEntriesByName(name: string, type?: string): PerformanceEntry[] {
    return this.#entries.filter((entry) =>
      entry.name === name && (type === undefined || entry.entryType === type));
  }

  getEntriesByType(type: string): PerformanceEntry[] {
    return this.#entries.filter((entry) => entry.entryType === type);
  }

  clearMarks(markName?: string): void {
    this.#clear(MARK, markName);
  }

  clearMeasures(measureName?: string): void {
    this.#clear(MEASURE, measureName);
  }

  toJSON(): object {
    return { timeOrigin: this.timeOrigin };
  }

  #lastOf(
    end: string | number | undefined,
    start: string | number | undefined,
    duration: number | undefined,
  ): number {
    if (end !== undefined) {
      return this.#timeOf(end);
    }
    return start !== undefined && duration !== undefined
      ? this.#timeOf(start) + timeOf(duration)
      : performanceNow();
  }

  /** The time that `mark` is, or that of the last mark with that name. */
  #timeOf(mark: string | number): number {
    if (typeof mark === "number") {
      return timeOf(mark);
    }
    const found = this.#entries.findLast((entry) =>
      entry.entryType === MARK && entry.name === mark);
    if (found === undefined) {
      throw new DOMException(`The "${mark}" performance mark has not been set`, "SyntaxError");
    }
    return found.startTime;
  }

  #add(entry: PerformanceEntry): void {
    const after = this.#entries.findLastIndex((other) => other.startTime <= entry.startTime);
    this.#entries.splice(after + 1, 0, entry);
  }

  #clear(type: string, name: string | undefined): void {
    this.#entries = this.#entries.filter((entry) =>
      entry.entryType !== type || (name !== undefined && entry.name !== name));
  }
}

/**
 * The one of the core.
 * @example
 * ```ts
 * const start = performance.now();
 * console.log(performance.now() >= start); // true
 * ```
 */
export const performance: Performance = new Performance();
