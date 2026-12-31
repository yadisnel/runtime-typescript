// The settings of an application from their three sources.

import { HashMap } from "rt:collections";
import { type ConfigDef, defineConfig, loadConfig } from "rt:config";
import { Duration, PlainDate } from "rt:time";
import type { Max, Min } from "rt:validate";

interface Database {
  url: string;
  poolSize: i32 & Min<1> & Max<100>;
}

interface Settings {
  port: i32;
  mode: "blue" | "green";
  origins: string[];
  ratio?: number;
  debug: boolean;
  database: Database;
  timeout: Duration;
  since?: PlainDate;
  mail?: { host: string; user: string };
}

const def: ConfigDef<Settings> = defineConfig<Settings>({
  port: { env: "PORT", default: 3000, description: "Where it listens." },
  mode: { default: "blue" },
  origins: { default: [] },
  debug: { default: false },
  timeout: { default: Duration.seconds(30) },
  database: { url: { env: "DATABASE_URL", secret: true }, poolSize: { default: 10 } },
});

function read(variables: readonly (readonly [string, string])[], files: string[] = []): string {
  const env = new HashMap<string, string>();
  for (const [name, value] of variables) {
    env.set(name, value);
  }
  const loaded = loadConfig(def, { env, files });
  return loaded.isOk() ? JSON.stringify(loaded.value) : loaded.error.message;
}

export function run(): string {
  const url = ["DATABASE_URL", "db://u:p"] as const;
  return [
    read([url]),
    read([], ["settings.toml"]),
    read([url, ["PORT", "80"], ["APP_ORIGINS", "a, b"], ["APP_DATABASE_POOL_SIZE", "7"]], ["settings.toml"]),
    read([["APP_DEBUG", "true"], ["APP_RATIO", "0.5"], ["APP_ORIGINS", '["x,y"]']], ["settings.toml", "more.toml"]),
    read([["PORT", "abc"], ["APP_MODE", "red"]]),
    read([url, ["APP_DATABASE_POOL_SIZE", "500"], ["APP_MAIL_HOST", "h"], ["APP_ORIGINS", "[1]"]]),
    read([url, ["APP_TIMEOUT", "PT1M30S"], ["APP_SINCE", "2026-12-31"]]),
    read([url, ["APP_TIMEOUT", "a while"], ["APP_SINCE", "2026-13-31"]]),
    read([url], ["none.toml", "wrong.toml"]),
  ].join("\n");
}
