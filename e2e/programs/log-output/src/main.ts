// `rt.toml` names a file for the log and the program names another one. The second core starts later, and the entries of the
// first one go on to the file of the program.
import { coreId } from "rt:core";
import { configureLog, log } from "rt:log";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const ENTRIES = 100;

if (coreId() === 0) {
  configureLog({ output: { file: "program.log" } });
  for (let entry = 0; entry < ENTRIES; entry += 1) {
    log.info("entry", { entry });
    await sleep(Duration.millis(1));
  }
} else {
  await sleep(Duration.millis(200));
  configureLog({ output: { file: "program.log" } });
}
