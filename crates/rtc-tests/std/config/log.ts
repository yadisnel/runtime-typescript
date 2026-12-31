// The log writes `***` where an entry has a secret of the settings.
// @env: APP_TOKEN=s3cret "word"
// @env: APP_PIN=7
// @env: APP_NAME=shop

import { config, defineConfig } from "rt:config";
import { configureLog, log } from "rt:log";

interface Settings {
  name: string;
  token: string;
  pin: string;
  usual: string;
}

defineConfig<Settings>({ token: { secret: true }, pin: { secret: true }, usual: { default: "by default", secret: true } });

class Refused extends Error {
  override get stack(): string {
    return `Refused: ${this.message}`;
  }
}

export function run(): string {
  const settings = config<Settings>();
  log.info("settings", settings);
  log.info(`the token is ${settings.token}, of 7 words`, { usual: `it is ${settings.usual}`, pin: [settings.pin, "17"] });
  configureLog({ format: "pretty" });
  log.error("refused", { error: new Refused(`with ${settings.token}`) });
  return "done";
}
