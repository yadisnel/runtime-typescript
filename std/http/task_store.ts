// What a server that several processes share does for the runs of a task (044 FR-010).
import { Duration } from "../time/duration.ts";

/** How long the server waits for a word of the process that does a run before it gives the run to another one. */
export const LEASE: Duration = Duration.seconds(30);

/** A run that this process does. */
export interface TakenRun {
  /** The input, as `add` got it. */
  readonly data: string;
  /** From 1. The one of a process that ended in the middle counts too. */
  readonly attempt: i32;
  /** Says that the process still does it. */
  keep(): Promise<void>;
  /** Takes it out of the server. */
  end(): Promise<void>;
  /** Leaves it for another attempt after `delay`. */
  again(delay: Duration): Promise<void>;
}

/** The runs of a task. */
export interface TaskStore {
  /** Adds a run, unless there is `key` and a run with it waits to start. */
  add(data: string, delay: Duration, key: string | undefined): Promise<void>;
  /** Up to `count` runs whose time has come. It ends soon when there are none. */
  take(count: i32): AsyncIterable<TakenRun>;
}
