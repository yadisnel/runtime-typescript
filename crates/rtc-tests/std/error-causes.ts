// The `cause` of an error: any value, which the error keeps alive, and whether the error has one.
interface Reason {
  why: string;
}

const COUNT = 50;
const lines: string[] = [];

/** What a value is, with what it holds. */
function told(value: unknown): string {
  if (typeof value === "function") {
    return `function ${value === answer}`;
  }
  if (value instanceof Error) {
    return `error ${value.message}`;
  }
  if (value === undefined) {
    return "undefined none";
  }
  return typeof value === "symbol" ? "symbol" : `${typeof value} ${JSON.stringify(value)}`;
}

function answer(): number {
  return 42;
}

function rethrown(run: () => unknown): Error {
  try {
    run();
  } catch (e) {
    return new Error("out", { cause: e });
  }
  return new Error("nothing was thrown");
}

function values(): void {
  const reason: Reason = { why: "own" };
  const causes: unknown[] = [5, -0.5, "text", true, reason, answer, null, undefined, Symbol.iterator, [1, "two"]];
  for (const cause of causes) {
    const error = new RangeError("out", { cause });
    lines.push(`${told(error.cause)} ${error.cause === cause} ${"cause" in error}`);
  }
  const many = new AggregateError([new Error("one")], "many", { cause: 7 });
  lines.push(`${told(many.cause)} ${many.errors.length} ${"cause" in many}`);
  lines.push(told(rethrown(() => JSON.parse("{")).cause instanceof SyntaxError));
}

function absent(): void {
  const none = [new Error("a"), new TypeError("b", {}), new AggregateError([], "c")];
  lines.push(none.map((error) => `${"cause" in error} ${error.cause}`).join());
  const given: Error = new Error("d", { cause: undefined });
  const later = new Error("e");
  later.cause = undefined;
  lines.push(`${"cause" in given} ${"cause" in later} ${Object.keys(given).length}`);
  // The runtime makes this one.
  try {
    decodeURIComponent("%");
  } catch (error) {
    lines.push(error instanceof URIError ? `${"cause" in error} ${error.cause}` : "another error");
  }
}

const kept: Error[] = [];

function fill(): void {
  for (let at = 0; at < COUNT; at += 1) {
    const text = ["cau", `se ${at}`].join("");
    const reason: Reason = { why: text };
    kept.push(new Error("text", { cause: text }), new Error("object", { cause: reason }));
    kept.push(new Error("function", { cause: () => text }), new Error("number", { cause: at + 0.5 }));
    kept.push(new Error("deep", { cause: new TypeError(text, { cause: [text] }) }));
  }
}

function alive(): string {
  const texts = kept.map(({ cause }) => {
    if (cause instanceof Error) {
      return `${cause.message} ${told(cause.cause)}`;
    }
    return typeof cause === "function" ? "function" : told(cause);
  });
  return texts.join();
}

let collected: () => void = () => {};
const registry = new FinalizationRegistry<number>(() => collected());

function lose(): void {
  for (let at = 0; at < COUNT; at += 1) {
    registry.register({ at }, at);
  }
}

/** Fills the memory of new objects some times, while the errors have what nothing else has. */
function churn(): number {
  let total = 0;
  for (let at = 0; at < 200_000; at += 1) {
    total += [`${at}`, "x"].join("-").length;
  }
  return total;
}

export async function run(): Promise<string> {
  values();
  absent();
  fill();
  const before = alive();
  lines.push(String(churn()), String(before === alive()));
  const wait = new Promise<void>((resolve) => {
    collected = resolve;
  });
  lose();
  await wait;
  lines.push(String(before === alive()), before.slice(0, 120));
  return lines.join("\n");
}
