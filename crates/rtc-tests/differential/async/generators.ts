// Generators that wait: the order of their steps, their ends and their errors, against promises that settle meanwhile.

const steps: string[] = [];

async function* counted(name: string, last: number): AsyncGenerator<number, string> {
  try {
    for (let value = 1; value <= last; value += 1) {
      await null;
      steps.push(`${name}${value}`);
      yield value;
    }
    return "end";
  } finally {
    await null;
    steps.push(`${name} over`);
  }
}

async function* joined(): AsyncGenerator<number> {
  const end = yield* counted("x", 2);
  steps.push(end);
  yield 9;
}

function* promised(): Generator<Promise<number>> {
  yield Promise.resolve(1);
  yield Promise.reject(new RangeError("second"));
}

async function drained(source: AsyncIterable<number> | Iterable<number | Promise<number>>, most = 99): Promise<string> {
  const values: number[] = [];
  try {
    for await (const value of source) {
      values.push(value);
      if (values.length === most) {
        break;
      }
    }
  } catch (error) {
    steps.push(String(error));
  }
  return values.join();
}

async function ticks(count: number): Promise<void> {
  for (let tick = 1; tick <= count; tick += 1) {
    await null;
    steps.push(`t${tick}`);
  }
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  const take = (result: unknown): void => {
    lines.push(`${JSON.stringify(result)} [${steps.join(" ")}]`);
    steps.length = 0;
  };
  take(await drained(counted("a", 3)));
  take(await drained(counted("b", 3), 1));
  take(await drained(joined()));
  take(await drained(promised()));
  const both = await Promise.all([drained(counted("c", 2)), ticks(6)]);
  take(both[0]);
  const asked = counted("d", 1);
  take(await Promise.all([asked.next(), asked.next(), asked.next()]));
  const left = counted("e", 5);
  await left.next();
  take(await left.return("early"));
  take(await left.next());
  const failed = counted("f", 5);
  await failed.next();
  take(await failed.throw(new Error("stop")).catch(String));
  take(await counted("g", 1).return(Promise.resolve("kept")));
  return lines.join("\n");
}

console.log(await run());
