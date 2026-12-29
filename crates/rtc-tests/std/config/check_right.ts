// `--check-config` with settings that are right (054 FR-001).
// @arg: --check-config
// @env: PORT=80
// @exits: 0

import { defineConfig } from "rt:config";

defineConfig<{ port: i32 }>({ port: { env: "PORT" } });
console.log("it went on");

export function run(): string {
  return "it ran";
}
