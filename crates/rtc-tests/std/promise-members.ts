// The members of `Promise`: what they give and the order in which their callbacks run.
const log: string[] = [];

function note(text: string): void {
  log.push(text);
}

function describe(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : "no error";
}

async function made(): Promise<void> {
  const one = new Promise<number>((resolve) => {
    note("the executor runs at once");
    resolve(1);
    resolve(2);
  });
  note(`one ${await one}`);
  const failed = new Promise<number>((_, reject) => {
    reject(new RangeError("out"));
    reject(new Error("late"));
  });
  try {
    await failed;
  } catch (error) {
    note(describe(error));
  }
  const thrown = new Promise<string>(() => {
    throw new TypeError("thrown");
  });
  note(await thrown.catch((error: unknown) => describe(error)));
  const nested = new Promise<number>((resolve) => resolve(one));
  note(`nested ${await nested}`);
  const { promise, resolve } = Promise.withResolvers<string>();
  resolve("outside");
  note(await promise);
}

async function chained(): Promise<void> {
  const base = Promise.resolve(3);
  note(`then ${await base.then((value) => value * 2)}`);
  note(`then of a promise ${await base.then((value) => Promise.resolve(`p${value}`))}`);
  note(`skipped catch ${await base.catch(() => 0)}`);
  const failed: Promise<number> = Promise.reject(new Error("no"));
  note(`both ${await failed.then((value) => value, () => -1)}`);
  note(`caught ${await failed.catch(() => "caught")}`);
  note(`finally ${await base.finally(() => note("ends"))}`);
  try {
    await failed.finally(() => note("ends too"));
  } catch (error) {
    note(describe(error));
  }
  try {
    await base.finally(() => {
      throw new Error("from finally");
    });
  } catch (error) {
    note(describe(error));
  }
  note(`tried ${await Promise.try((a: number, b: number) => a + b, 1, 2)}`);
  const made = Promise.resolve(1);
  const atOnce = await Promise.try((): number => {
    throw new Error("at once");
  }).catch(describe);
  note(`the same ${Promise.try(() => made) === made} ${atOnce}`);
}

async function together(): Promise<void> {
  const [count, name] = await Promise.all([Promise.resolve(1), "two"]);
  note(`${count + 1} ${name.toUpperCase()}`);
  const squares = await Promise.all([1, 2, 3].map(async (n) => n * n));
  note(squares.join(" "));
  const none: Promise<number>[] = [];
  note(`${(await Promise.all(none)).length}`);
  try {
    await Promise.all([Promise.reject(new Error("first")), Promise.reject(new Error("second"))]);
  } catch (error) {
    note(describe(error));
  }
  note(`race ${await Promise.race([Promise.resolve("a"), Promise.resolve("b")])}`);
}

async function order(): Promise<void> {
  const first = Promise.resolve().then(() => note("1")).then(() => note("3")).then(() => note("5"));
  const second = Promise.resolve().then(() => note("2")).then(() => note("4")).then(() => note("6"));
  const inner = Promise.resolve()
    .then(() => Promise.resolve("inner"))
    .then((text) => note(text));
  const steps = Promise.resolve()
    .then(() => note("s1"))
    .then(() => note("s2"))
    .then(() => note("s3"))
    .then(() => note("s4"))
    .then(() => note("s5"));
  await Promise.all([first, second, inner, steps]);
}

function shown(result: PromiseSettledResult<number | string>): string {
  return result.status === "fulfilled" ? `value ${result.value}` : `reason ${describe(result.reason)}`;
}

async function each(): Promise<void> {
  const failed: Promise<string> = Promise.reject(new RangeError("far"));
  const [first, second, third] = await Promise.allSettled([Promise.resolve(1), failed, "plain"]);
  note([shown(first), shown(second), shown(third)].join(", "));
  if (first.status === "fulfilled") {
    note(`next ${first.value + 1}`);
  }
  const all = await Promise.allSettled([1, 2].map((n) => (n > 1 ? Promise.reject(new Error("two")) : n)));
  note(all.map((result) => result.status).join(" "));
  note(`any ${await Promise.any([failed, Promise.resolve("good"), Promise.resolve("late")])}`);
  try {
    await Promise.any([failed, Promise.reject(new Error("also"))]);
  } catch (error) {
    note(describe(error));
    if (error instanceof AggregateError) {
      note(error.errors.map((inner) => describe(inner)).join("; "));
    }
  }
  const none: Promise<number>[] = [];
  try {
    await Promise.any(none);
  } catch (error) {
    note(describe(error));
  }
}

export async function run(): Promise<string> {
  await made();
  await chained();
  await together();
  await each();
  await order();
  return log.join("\n");
}
