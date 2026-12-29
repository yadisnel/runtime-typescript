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

/** The arguments of the process, without the name of the program. */
export function args(): string[] {
  return processArguments();
}

/** Ends the process with a code. */
export function exit(code: i32 = 0): never {
  processExit(code);
  throw new Error("The process did not end");
}
