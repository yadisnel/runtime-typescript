// How long the end of a process waits for the runs of its jobs and of its tasks (054).
import { Duration } from "../time/duration.ts";
import { programSetting } from "./native.ts";

/** The microseconds that the hooks of the end have, unless `shutdown.drain` says others (054). */
const DRAIN = "30000000";
/** The part of it that the runs have, so that what comes after them has the rest. */
const RUNS_PART = 0.9;

export function timeForRuns(): Duration {
  return Duration.micros(Number(programSetting("shutdown.drain") || DRAIN) * RUNS_PART);
}
