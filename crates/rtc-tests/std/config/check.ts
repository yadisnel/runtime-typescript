// `--check-config` says what is wrong with the settings and runs nothing else (054 FR-001).
// @arg: --check-config
// @env: APP_KEY=hunter2
// @exits: 78

import { defineConfig } from "rt:config";

interface Settings {
  key: i32;
  port: i32;
}

defineConfig<Settings>({ key: { secret: true }, port: { env: "PORT" } });
console.log("it went on");

export function run(): string {
  return "it ran";
}
