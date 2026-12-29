// The log and `console` go to the same buffer of each core, and the program ends after the last line (038). The
// level of the module `files` says whether the entries go to a file, and that of `fatal` how the program ends.
import { coreId, submitTo } from "rt:core";
import { configureLog, log, logger } from "rt:log";

const ENTRIES = 500;

if (logger("files").enabled("debug")) {
  configureLog({ output: { file: "app.log", rotate: { maxBytes: 20_000, keep: 2 } } });
}

function writeAll(): void {
  for (let entry = 0; entry < ENTRIES; entry += 1) {
    log.info("entry", { entry });
    console.log(`line ${coreId()} ${entry}`);
  }
}

if (coreId() === 0) {
  log.debug("not written");
  logger("quiet").warn("not written");
  writeAll();
  await submitTo(1, () => writeAll());
  if (logger("fatal").enabled("debug")) {
    log.fatal("the end", { why: new Error("no disk") });
  }
}
