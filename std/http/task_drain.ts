// The end of the process with runs of tasks that have not ended (044 FR-010, 054).
import { timeForRuns } from "../jobs/drain.ts";
import { pause } from "../timer/pause.ts";
import { beforeStops } from "./lifecycle.ts";

/** The runs of a task. */
interface Drained {
  /** Waits for those that this process has to do before it ends. */
  drain(): Promise<void>;
}

const open = new Set<Drained>();
let isFollowed = false;

/** Waits for the runs, but not so long that the hooks of the program have no time. */
async function drain(): Promise<void> {
  const ended = Promise.all([...open].map((runs) => runs.drain()));
  const isOver = new AbortController();
  await Promise.race([ended, pause(timeForRuns(), isOver.signal)]);
  isOver.abort();
}

/** Has the process wait for `runs` before it ends, until `leave`. */
export function enter(runs: Drained): void {
  if (!isFollowed) {
    isFollowed = true;
    beforeStops(drain);
  }
  open.add(runs);
}

export function leave(runs: Drained): void {
  open.delete(runs);
}
