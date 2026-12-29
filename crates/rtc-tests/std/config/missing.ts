// An application whose settings are wrong ends before it does anything, with everything that is wrong (039 FR-002).
// @env: PORT=abc
// @env: APP_KEY=hunter2
// @exits: 78

import { config, defineConfig } from "rt:config";

interface Settings {
  databaseUrl: string;
  port: i32;
  key: i32;
}

defineConfig<Settings>({
  databaseUrl: { env: "DATABASE_URL" },
  port: { env: "PORT", default: 3000 },
  key: { secret: true },
});

export function run(): string {
  const { port } = config<Settings>();
  return `it went on with ${port}`;
}
