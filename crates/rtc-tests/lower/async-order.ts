// `await` always goes on in a later microtask, and the microtasks run in the order they were queued (009 FR-005).
const steps: string[] = [];

async function plain(name: string, turns: number): Promise<number> {
  for (let i = 0; i < turns; i++) {
    steps.push(`${name}${i}`);
    await i;
  }
  return turns;
}

async function inner(): Promise<string> {
  steps.push("inner");
  return "value";
}

// A returned promise is followed: its value comes later than that of an `await`.
async function follows(): Promise<string> {
  return inner();
}

async function waits(): Promise<string> {
  return await inner();
}

async function log(name: string, work: Promise<string>): Promise<void> {
  steps.push(`${name}=${await work}`);
}

export async function run(): Promise<string> {
  const a = plain("a", 3);
  const b = plain("b", 2);
  steps.push("sync");
  const first = log("follows", follows());
  const second = log("waits", waits());
  steps.push(`${await a} ${await b}`);
  await first;
  await second;
  return steps.join(" ");
}
