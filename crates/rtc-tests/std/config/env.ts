// The environment of the process (039 FR-001).
// @env: RT_TEST_NAME=a=b
// @env: RT_TEST_EMPTY=

import { env } from "rt:config";

export function run(): string {
  let missing = "";
  try {
    env.require("RT_TEST_MISSING");
  } catch (error) {
    missing = error instanceof Error ? `${String(error.code)} ${error.message}` : "";
  }
  const copy = env.all();
  copy.set("RT_TEST_NAME", "changed");
  return [
    env.get("RT_TEST_NAME"),
    JSON.stringify(env.get("RT_TEST_EMPTY")),
    String(env.get("RT_TEST_MISSING")),
    env.require("RT_TEST_NAME"),
    String(copy.get("RT_TEST_NAME")),
    missing,
  ].join("\n");
}
