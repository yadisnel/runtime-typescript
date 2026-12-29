// A reload gives the new settings to the program, and one with wrong settings changes nothing (039 FR-003, FR-004).
// @env: RT_CONFIG=reload.toml
// @env: APP_TOKEN=s3cret
// @reloads: 3
// @exits: 0

import { exit } from "rt:cli";
import { config, configJson, defineConfig, onConfigReload } from "rt:config";

interface Settings {
  name: string;
  size: i32;
  token: string;
}

defineConfig<Settings>({ size: { default: 1 }, token: { secret: true } });

export async function run(): Promise<string> {
  const first = config<Settings>();
  onConfigReload<Settings>((next) => {
    if (next.name === "second") {
      throw new Error("no second");
    }
  });
  console.log(configJson());
  await new Promise<void>((resolve) => {
    onConfigReload<Settings>((next, previous) => {
      console.log(`${previous.name} ${previous.size} -> ${next.name} ${next.size}`);
      console.log(String(config<Settings>() === next));
      if (next.name === "third") {
        resolve();
      }
    });
  });
  console.log(`${first.name} ${config<Settings>().name}`);
  return exit();
}
