// In which order the code of promises, `async` functions, microtasks and timers runs.

const log: string[] = [];

async function steps(name: string, count: number): Promise<string> {
  for (let i = 0; i < count; i += 1) {
    log.push(`${name}${i}`);
    await null;
  }
  return name;
}

async function returned(kind: "value" | "promise" | "await"): Promise<number> {
  if (kind === "value") {
    return 1;
  }
  return kind === "promise" ? Promise.resolve(2) : await Promise.resolve(3);
}

function wait(ms: number, name: string): Promise<string> {
  return new Promise((resolve) => {
    setTimeout(() => {
      log.push(`timer ${name}`);
      resolve(name);
    }, ms);
  });
}

function taken(): string {
  const text = log.join();
  log.length = 0;
  return text;
}

async function failures(): Promise<string> {
  const settled = await Promise.allSettled([
    Promise.reject(new TypeError("one")),
    steps("s", 1),
    (async () => {
      throw new RangeError("two");
    })(),
  ]);
  const told = settled.map((one) => one.status === "fulfilled" ? one.value : `${one.reason}`);
  const any = await Promise.any([Promise.reject(new Error("no")), wait(1, "any")]);
  try {
    await Promise.all([wait(1, "late"), Promise.reject(new Error("first"))]);
  } catch (error) {
    told.push(String(error));
  } finally {
    told.push("finally");
  }
  return `${told.join()} ${any}`;
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  const both = Promise.all([steps("a", 3), steps("b", 2)]);
  log.push("sync");
  lines.push((await both).join(), taken());
  void returned("promise").then((n) => log.push(`p${n}`));
  void returned("await").then((n) => log.push(`w${n}`));
  void returned("value").then((n) => log.push(`v${n}`));
  queueMicrotask(() => log.push("micro"));
  Promise.resolve().then(() => log.push("then")).finally(() => log.push("final")).then(() => log.push("last"));
  setTimeout(() => log.push("timer 0"), 0);
  log.push("sync");
  await wait(5, "end");
  lines.push(taken(), await failures(), await Promise.race([wait(20, "slow"), wait(1, "fast")]));
  await wait(30, "all");
  lines.push(taken());
  return lines.join("\n");
}

console.log(await run());
