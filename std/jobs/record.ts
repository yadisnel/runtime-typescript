// The runs of a job (044 FR-022): a line of JSON for each attempt in `<jobs.storage>/<job>.jsonl`.

import { appendFile, exists, mkdir, readText, writeText } from "../fs/file.ts";
import { Timestamp } from "../time/timestamp.ts";

export type Result = "done" | "failed" | "skipped";

export interface RunRecord {
  readonly scheduledAt: Timestamp;
  readonly startedAt: Timestamp;
  readonly endedAt: Timestamp;
  /** From 1; 0 for a run that was skipped. */
  readonly attempt: i32;
  readonly result: Result;
  readonly core: i32;
  readonly error?: string;
}

/** Where the runs of a job are written. */
export interface RunRecords {
  /** The last time of the schedule that has a record. */
  open(): Promise<i64 | undefined>;
  add(record: RunRecord): Promise<void>;
  /** The lines of the last `count` records, the newest first. */
  recent(count: i32): Promise<string[]>;
}

/** The lines that stay when the file is written again, which happens when it has twice as many. */
export const KEPT: i32 = 1000;

export function lineOf(record: RunRecord): string {
  return JSON.stringify({
    scheduledAt: record.scheduledAt.toString(),
    startedAt: record.startedAt.toString(),
    endedAt: record.endedAt.toString(),
    milliseconds: Math.round(record.startedAt.until(record.endedAt).totalMillis()),
    attempt: record.attempt,
    result: record.result,
    core: record.core,
    error: record.error,
  });
}

/** The time of the schedule in a line, unless the process ended while it wrote it. */
function scheduledIn(line: string): i64 | undefined {
  const found = /^\{"scheduledAt":"([^"]+)".*\}$/u.exec(line)?.[1];
  return found === undefined ? undefined : Timestamp.parse(found).epochSeconds;
}

export function textOf(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : `${error}`;
}

export class Records implements RunRecords {
  readonly #folder: string;
  readonly #path: string;
  #lines: string[] = [];
  /** The write before the next one. */
  #written: Promise<void> = Promise.resolve();

  constructor(folder: string, job: string) {
    this.#folder = folder;
    this.#path = `${folder}/${job}.jsonl`;
  }

  /** Reads the file, and gives the last time of the schedule that it has. */
  async open(): Promise<i64 | undefined> {
    await mkdir(this.#folder, { recursive: true });
    if (!(await exists(this.#path))) {
      return undefined;
    }
    const lines = (await readText(this.#path)).split("\n");
    let last: i64 | undefined = undefined;
    for (const line of lines) {
      const second = scheduledIn(line);
      if (second !== undefined) {
        this.#lines.push(line);
        last = last === undefined || second > last ? second : last;
      }
    }
    // The file ends in a whole line, also when the process ended while it wrote the last one.
    await this.#rewrite();
    return last;
  }

  /** Writes a record after those before it. */
  add(record: RunRecord): Promise<void> {
    const line = lineOf(record);
    const before = this.#written;
    const write = async (): Promise<void> => {
      // A write that fails is an error of its own record, not of those after it.
      await Promise.allSettled([before]);
      await this.#append(line);
    };
    this.#written = write();
    return this.#written;
  }

  async recent(count: i32): Promise<string[]> {
    return this.#lines.slice(-count).reverse();
  }

  async #append(line: string): Promise<void> {
    this.#lines.push(line);
    await (this.#lines.length > 2 * KEPT ? this.#rewrite() : appendFile(this.#path, `${line}\n`));
  }

  async #rewrite(): Promise<void> {
    this.#lines = this.#lines.slice(-KEPT);
    const text = this.#lines.map((line) => `${line}\n`).join("");
    await writeText(this.#path, text, { atomic: true });
  }
}
