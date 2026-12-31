// divergence: JD-131
// The object of a module is no value.
import * as counter from "./graph/counter.ts";

function names(value: object): string {
  return Object.keys(value).sort().join();
}

export function run(): string {
  return names(counter);
}

console.log(run());
