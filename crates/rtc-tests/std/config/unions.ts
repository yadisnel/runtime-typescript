// The text of a variable for a setting that has several types.

import { HashMap } from "rt:collections";
import { defineConfig, loadConfig } from "rt:config";

interface Settings {
  key: string | null;
  id: string | number;
  flag: string | boolean;
  count: i32 | null;
  names: string[] | null;
  tier: "1" | "2" | null;
  level: "low" | 7;
}

const def = defineConfig<Settings>({
  key: { env: "KEY" },
  id: { env: "ID" },
  flag: { env: "FLAG" },
  count: { env: "COUNT" },
  names: { env: "NAMES" },
  tier: { env: "TIER" },
  level: { env: "LEVEL" },
});

function read(key: string, id: string, flag: string, count: string, names: string, tier: string, level: string): string {
  const env = new HashMap<string, string>([
    ["KEY", key],
    ["ID", id],
    ["FLAG", flag],
    ["COUNT", count],
    ["NAMES", names],
    ["TIER", tier],
    ["LEVEL", level],
  ]);
  const loaded = loadConfig(def, { env, files: [] });
  return loaded.isOk() ? JSON.stringify(loaded.value) : loaded.error.message;
}

export function run(): string {
  return [
    read("12345", "12", "true", "3", "a, b", "1", "low"),
    read("true", "0012", "1", "null", "", "null", "7"),
    read("null", "[1]", "yes", "5", "null", "2", "low"),
    read("a", "b", "c", "many", "[1]", "3", "8"),
  ].join("\n");
}
