// @dated
// The log works in the build, with none of the settings of the machine.
import { log, logger } from "rt:log";

const told = comptime(() => {
  log.info("a line of the build", { pages: 3 });
  return `${logger("shop").enabled("info")} ${log.enabled("debug")}`;
});

export function run(): string {
  return told;
}
