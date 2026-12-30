import { type LogLevel, configureLog, log, logger } from "rt:log";

/** Whether a call throws an error with this code. */
function codeOf(call: () => void): string {
  try {
    call();
  } catch (error) {
    if (error instanceof Error) {
      return `${error.name} ${error.code ?? "-"}`;
    }
  }
  return "nothing";
}

class Failure extends Error {
  override name = "Failure";
  override code = "ERR_FAILURE";
  override get stack(): string {
    return "Failure: broken\n    at one";
  }
}

class Inner extends TypeError {
  override get stack(): string {
    return "TypeError: inner";
  }
}

const LONG: i64 = 9007199254740993;

function values(): void {
  const cycle: { name: string; self: object | undefined } = { name: "a", self: undefined };
  cycle.self = cycle;
  const kept = { no: undefined, none: null, nan: NaN, yes: true };
  log.info("scalars", { text: "a \"b\"", n: 1.5, long: LONG, big: 2n ** 70n, ...kept });
  log.info("objects", {
    list: [1, "two", [3]],
    map: new Map([["k", 1]]),
    set: new Set(["x"]),
    at: new Date(0),
    bytes: new Uint8Array(3),
    cycle,
  });
  log.info("two\nlines", { msg: "own", f: () => 1 });
}

function secrets(): void {
  log.warn("hidden", { Password: "p", user: { token: "t", id: 7 }, list: [{ cookie: "c" }], map: new Map([["secret", 1]]) });
  configureLog({ redact: ["iban"] });
  log.warn("more", { iban: "ES00", token: "t", id: 1 });
}

function levels(): void {
  const sql = logger("rt:sql/pool");
  log.debug("not written");
  configureLog({ level: "warn,rt:sql=debug" });
  log.info("not written");
  sql.debug("written");
  const all: LogLevel[] = ["trace", "debug", "info", "warn", "error", "fatal"];
  log.error(all.filter((level) => log.enabled(level)).join(" "));
  log.withLevel("trace").trace("its own level");
  const request = log.child({ route: "/a", id: 1 }, { module: "web" });
  request.warn("child", { id: 2 });
  request.child({ user: "u" }).error("grandchild");
  configureLog({ level: "off" });
  log.error("not written");
  configureLog({ level: "info" });
  log.error(codeOf(() => configureLog({ level: "loud" })));
  log.error(codeOf(() => configureLog({ output: { file: "/none/a.log" } })));
  log.error(codeOf(() => configureLog({ output: { file: "a.log", rotate: { maxBytes: 0 } } })));
}

function samples(): void {
  configureLog({ sample: { trace: 0, debug: 0, info: 0, warn: 1, error: 1, fatal: 1 } });
  log.info("not written");
  log.warn("kept");
  configureLog({ sample: { trace: 1, debug: 1, info: 1, warn: 1, error: 1, fatal: 1 } });
}

function errors(): void {
  const error = new Failure("broken", { cause: new Inner("inner") });
  log.error("failed", { error });
}

function formats(): void {
  configureLog({ format: "text" });
  log.info("a text", { word: "w", words: "two words", n: 1, "a key": "", token: "t" });
  log.info("a\tb");
  errors();
  configureLog({ format: "pretty" });
  log.warn("pretty", { word: "w" });
  errors();
  configureLog({ format: "json" });
}

export function run(): string {
  values();
  secrets();
  levels();
  samples();
  errors();
  formats();
  return "done";
}
