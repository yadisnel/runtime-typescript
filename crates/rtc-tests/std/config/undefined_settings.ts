// `config` without settings (039 FR-001).

import { config } from "rt:config";

export function run(): string {
  try {
    return JSON.stringify(config<{ port: i32 }>());
  } catch (error) {
    return error instanceof Error ? error.message : "";
  }
}
