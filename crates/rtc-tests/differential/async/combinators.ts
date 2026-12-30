// The order in which the combinators of promises settle, and what they give.

const log: string[] = [];

async function after(turns: number, name: string): Promise<string> {
  for (let turn = 0; turn < turns; turn += 1) {
    await null;
  }
  log.push(name);
  return name;
}

async function failing(turns: number, name: string): Promise<string> {
  await after(turns, name);
  throw new Error(name);
}

function reason(error: unknown): string {
  if (error instanceof AggregateError) {
    return `all: ${error.errors.map(reason).join("+")}`;
  }
  return error instanceof Error ? error.message : "another";
}

async function* counted(count: number): AsyncGenerator<string, void, void> {
  try {
    for (let at = 0; at < count; at += 1) {
      yield await after(1, `step ${at}`);
    }
  } finally {
    log.push("closed");
  }
}

export async function run(): Promise<string> {
  log.push((await Promise.all([after(3, "a"), after(1, "b"), after(2, "c")])).join());
  log.push(await Promise.race([after(3, "slow"), after(1, "fast")]));
  log.push(await Promise.any([failing(1, "bad"), after(2, "good")]));
  log.push(await Promise.any([failing(2, "x"), failing(1, "y")]).catch(reason));
  log.push(await Promise.all([after(1, "kept"), failing(1, "lost")]).then((all) => all.join(), reason));
  const settled = await Promise.allSettled([after(1, "yes"), failing(2, "no")]);
  log.push(settled.map((one) => one.status === "fulfilled" ? one.value : reason(one.reason)).join());
  for await (const step of counted(5)) {
    if (step === "step 2") {
      break;
    }
  }
  const { promise, resolve } = Promise.withResolvers<string>();
  promise.finally(() => log.push("finally")).then((value) => log.push(value));
  resolve("resolved");
  queueMicrotask(() => log.push("microtask"));
  await after(4, "end");
  return log.join("\n");
}

console.log(await run());
