// The process that does each run of a job. The processes share a state for each job in a server, and one
// that changes it says which one it has read, so of two changes at once only the first is made.

import { json } from "../json/mod.ts";
import { type Logger, logger } from "../log/mod.ts";
import { monotonicNanos } from "../time/clock.ts";
import { Duration } from "../time/duration.ts";
import { pause } from "../timer/pause.ts";
import { sleep } from "../timer/sleep.ts";
import { crypto } from "../web/crypto.ts";
import { detached } from "./native.ts";
import { KEPT, lineOf, type RunRecord, type RunRecords, textOf } from "./record.ts";

/** A state as the server has it. */
export interface Stored {
  readonly state: string;
  /** The number of the change that wrote it, from 1. */
  readonly revision: i64;
}

/** What the servers do for the jobs. */
interface Board {
  read(job: string): Promise<Stored | undefined>;
  /** Writes the state if the last change is `revision`, 0 when there is none, and says whether it did. */
  write(job: string, state: string, revision: i64): Promise<boolean>;
  /** Keeps the line of a run in one of the `KEPT` places of a job, instead of the one that was there. */
  record(job: string, place: i64, line: string): Promise<void>;
  /** The line in a place of a job. */
  line(job: string, place: i64): Promise<string | undefined>;
}

/** A run that a process does. */
interface Held {
  readonly second: i64;
  readonly holder: string;
  /** It changes while the process lives. */
  readonly beat: i64;
}

interface State {
  /** The last runs that ended, in their order. */
  readonly ended: i64[];
  readonly held: Held[];
  /** The records that there have been. */
  readonly records: i64;
}

/** A run that this process does. */
interface Turn {
  /** Aborted when the server says nothing for so long that another process may do the run. */
  readonly lost: AbortSignal;
  end(): Promise<void>;
}

/** How often a process says that it lives, and looks at the runs of others. */
const BEAT = Duration.seconds(5);
/** After how long without a word another process does the run. */
const LEASE = Duration.seconds(15);
/** The runs that ended that a state has. An older one ended too, since no process waits for it. */
const ENDED = 100;

const EMPTY: State = { ended: [], held: [], records: 0 };

let board: Board | undefined;

/** Has the jobs share their runs through `shared`. */
export function lead(shared: Board): void {
  board = shared;
}

export function sharedBoard(): Board | undefined {
  return board;
}

function hasEnded({ ended }: State, second: i64): boolean {
  const [oldest] = ended;
  return ended.includes(second) ||
    (ended.length >= ENDED && oldest !== undefined && second < oldest);
}

function without(held: readonly Held[], second: i64): Held[] {
  return held.filter((one) => one.second !== second);
}

export class Leader implements RunRecords {
  readonly #board: Board;
  readonly #job: string;
  readonly #holder: string = crypto.randomUUID();
  readonly #log: Logger;

  constructor(shared: Board, job: string) {
    this.#board = shared;
    this.#job = job;
    this.#log = logger("jobs").child({ job });
  }

  /** The time of the last run that ended. */
  async open(): Promise<i64 | undefined> {
    return (await this.#sure(() => this.#read())).state.ended.at(-1);
  }

  async add(record: RunRecord): Promise<void> {
    let place: i64 = 0;
    await this.#change((state) => {
      place = state.records % KEPT;
      return { ...state, records: state.records + 1 };
    });
    await this.#board.record(this.#job, place, lineOf(record));
  }

  async recent(count: i32): Promise<string[]> {
    const { records } = (await this.#read()).state;
    const places: i64[] = [];
    for (let at = records - 1; at >= 0 && at >= records - count; at -= 1) {
      places.push(at % KEPT);
    }
    const lines = await Promise.all(places.map((place) => this.#board.line(this.#job, place)));
    return lines.filter((line) => line !== undefined);
  }

  /** Whether some process does the run. */
  async isHeld(second: i64): Promise<boolean> {
    const { state } = await this.#sure(() => this.#read());
    return state.held.some((one) => one.second === second);
  }

  /**
   * Waits until this process may do the run. Gives nothing when another one has done it, and once `closing` is aborted,
   * when the run is left for the others.
   */
  async claim(second: i64, closing: AbortSignal): Promise<Turn | undefined> {
    let seen: Held | undefined = undefined;
    let since: i64 = 0;
    while (!closing.aborted) {
      const now = monotonicNanos();
      const isOld = now - since >= LEASE.totalNanos;
      const found = await this.#sure(
        async () => closing.aborted ? "ended" : await this.#take(second, isOld ? seen : undefined),
        closing,
      );
      if (found === "ended") {
        return undefined;
      }
      if (found === "taken") {
        if (!closing.aborted) {
          return this.#turn(second);
        }
        await this.#sure(() => this.#leave(second));
        return undefined;
      }
      if (seen === undefined || seen.holder !== found.holder || seen.beat !== found.beat) {
        seen = found;
        since = now;
      }
      await pause(BEAT, closing);
    }
    return undefined;
  }

  /** Leaves a run that this process took and has not begun. */
  async #leave(second: i64): Promise<void> {
    await this.#change((state) => {
      const isOwn = state.held.some((one) => one.second === second && one.holder === this.#holder);
      return isOwn ? { ...state, held: without(state.held, second) } : undefined;
    });
  }

  /** Takes a run that nobody has, or that `dead` has not said a word about. Gives who has it otherwise. */
  async #take(second: i64, dead: Held | undefined): Promise<Held | "taken" | "ended"> {
    let found: Held | "taken" | "ended" = "taken";
    await this.#change((state) => {
      const holder = state.held.find((one) => one.second === second);
      const isDead =
        holder !== undefined && holder.holder === dead?.holder && holder.beat === dead.beat;
      if (hasEnded(state, second)) {
        found = "ended";
        return undefined;
      }
      // Its own is one whose answer was lost.
      if (holder !== undefined && !isDead && holder.holder !== this.#holder) {
        found = holder;
        return undefined;
      }
      found = "taken";
      const own: Held = { second, holder: this.#holder, beat: 0 };
      return { ...state, held: [...without(state.held, second), own] };
    });
    return found;
  }

  #turn(second: i64): Turn {
    const lost = new AbortController();
    const ended = new AbortController();
    detached(this.#live(second, lost, ended.signal));
    return {
      lost: lost.signal,
      end: async () => {
        ended.abort();
        if (!lost.signal.aborted) {
          await this.#sure(() => this.#end(second));
        }
      },
    };
  }

  /** Says that the process lives until the run ends. */
  async #live(second: i64, lost: AbortController, ended: AbortSignal): Promise<void> {
    let last = monotonicNanos();
    let isOwn = true;
    while (isOwn && monotonicNanos() - last < LEASE.totalNanos) {
      try {
        await sleep(BEAT, ended);
      } catch {
        return;
      }
      const now = monotonicNanos();
      try {
        isOwn = await this.#beat(second);
        last = now;
      } catch (error) {
        this.#failed(error);
      }
    }
    if (!ended.aborted) {
      this.#log.error("Another process may do the run of the job", {});
      lost.abort(new Error("Another process may do the run"));
    }
  }

  async #beat(second: i64): Promise<boolean> {
    let isOwn = false;
    await this.#change((state) => {
      const own = state.held.find((one) => one.second === second && one.holder === this.#holder);
      isOwn = own !== undefined;
      return own === undefined
        ? undefined
        : { ...state, held: [...without(state.held, second), { ...own, beat: own.beat + 1 }] };
    });
    return isOwn;
  }

  async #end(second: i64): Promise<void> {
    await this.#change((state) => {
      const own = state.held.find((one) => one.second === second);
      if (own?.holder !== this.#holder) {
        return undefined;
      }
      const ended = [...state.ended, second].sort((a, b) => (a < b ? -1 : 1)).slice(-ENDED);
      return { ...state, ended, held: without(state.held, second) };
    });
  }

  async #read(): Promise<{ state: State; revision: i64 }> {
    const stored = await this.#board.read(this.#job);
    return stored === undefined
      ? { state: EMPTY, revision: 0 }
      : { state: json.parse<State>(stored.state), revision: stored.revision };
  }

  /** Writes what `next` makes of the state, unless it gives nothing; it starts again when another process came first. */
  async #change(next: (state: State) => State | undefined): Promise<void> {
    let isWritten = false;
    while (!isWritten) {
      const { state, revision } = await this.#read();
      const changed = next(state);
      isWritten =
        changed === undefined ||
        await this.#board.write(this.#job, json.stringify(changed), revision);
    }
  }

  /**
   * What `ask` gives, however long the server takes to come back: a run without an answer could be done twice. It asks
   * again at once when `soon` is aborted.
   */
  async #sure<T>(ask: () => Promise<T>, soon?: AbortSignal): Promise<T> {
    for (;;) {
      try {
        return await ask();
      } catch (error) {
        this.#failed(error);
      }
      await (soon === undefined ? sleep(BEAT) : pause(BEAT, soon));
    }
  }

  #failed(error: unknown): void {
    this.#log.error("The server that the jobs share does not answer", { error: textOf(error) });
  }
}
