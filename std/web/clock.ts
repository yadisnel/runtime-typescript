// The clock of the web standards (021 FR-010): it starts when the program does, and never goes back.
import { consoleTime } from "../lang/native.ts";

const START = consoleTime();

/** The milliseconds since the program started, with their fraction. */
export function performanceNow(): number {
  return consoleTime() - START;
}
