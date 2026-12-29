// The environment as the program reads it (039 FR-001).

import { HashMap } from "rt:collections";

import { environment } from "../cli/process.ts";

/** The value of a variable of the environment. */
export function get(name: string): string | undefined {
  return environment().get(name);
}

/** The value of a variable that has to be set. */
export function require(name: string): string {
  const value = get(name);
  if (value === undefined) {
    const error = new Error(`The variable ${name} of the environment is not set`);
    error.code = "ERR_ENV_MISSING";
    throw error;
  }
  return value;
}

/** A copy of the environment, as it was when the process started. */
export function all(): HashMap<string, string> {
  const copy = new HashMap<string, string>();
  for (const [name, value] of environment()) {
    copy.set(name, value);
  }
  return copy;
}
