// The clock of the web standards: it starts when the program does, and never goes back.
import { consoleTime } from "../lang/native.ts";

/** The milliseconds since the program started, with their fraction. */
export function performanceNow(): number {
  return consoleTime();
}
