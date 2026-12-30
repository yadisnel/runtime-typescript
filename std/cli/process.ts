// The process as a program sees it (039 FR-001): its arguments, its environment and its end.

import { processArguments, processExit, processVariables } from "./native.ts";

let variables: ReadonlyMap<string, string> | null = null;

/** The variables of the environment, read once. */
export function environment(): ReadonlyMap<string, string> {
  if (variables === null) {
    const texts = processVariables();
    const read = new Map<string, string>();
    for (let at = 0; at + 1 < texts.length; at += 2) {
      read.set(texts[at] ?? "", texts[at + 1] ?? "");
    }
    variables = read;
  }
  return variables;
}

/** Makes `given` the variables that the program reads from now on, as a test does (055 FR-005). */
export function replaceEnvironment(given: ReadonlyMap<string, string>): void {
  variables = given;
}

/**
 * The arguments of the process, without the name of the program.
 * @example
 * ```ts
 * const [file = "input.txt"] = args();
 * console.log(file.length > 0); // true
 * ```
 */
export function args(): string[] {
  return processArguments();
}

/**
 * Ends the process with a code.
 * @example
 * ```ts
 * function stop(problem: string): never {
 *   console.error(problem);
 *   exit(1);
 * }
 * ```
 */
export function exit(code: i32 = 0): never {
  processExit(code);
  throw new Error("The process did not end");
}
