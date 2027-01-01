// divergence: JD-131
// The object of a module is no value. Each program of these runs as `main.ts`, so this is its own module.
import * as own from "./main.ts";

function names(value: object): string {
  return Object.keys(value).sort().join();
}

export function run(): string {
  return names(own);
}

console.log(run());
