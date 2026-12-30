// The environment as the program reads it (039 FR-001).

import { HashMap } from "rt:collections";

import { environment } from "../cli/process.ts";

/**
 * The value of a variable of the environment.
 * @example
 * ```ts
 * console.log(env.get("NO_SUCH_VARIABLE") ?? "development"); // development
 * ```
 */
export function get(name: string): string | undefined {
  return environment().get(name);
}

/**
 * The value of a variable that has to be set.
 * @example
 * ```ts
 * function token(): string {
 *   return env.require("API_TOKEN");
 * }
 * ```
 */
export function require(name: string): string {
  const value = get(name);
  if (value === undefined) {
    const error = new Error(`The variable ${name} of the environment is not set`);
    error.code = "ERR_ENV_MISSING";
    throw error;
  }
  return value;
}

/**
 * A copy of the environment, as it was when the process started.
 * @example
 * ```ts
 * console.log(env.all().has("NO_SUCH_VARIABLE")); // false
 * ```
 */
export function all(): HashMap<string, string> {
  const copy = new HashMap<string, string>();
  for (const [name, value] of environment()) {
    copy.set(name, value);
  }
  return copy;
}
