// The work that a request leaves for later (044 FR-010): its attempts, its order, its keys and how much of it runs at once.
import { task } from "rt:http";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const seen: string[] = [];
const BACKOFF = Duration.millis(1);

interface Email {
  to: string;
  parts: string[];
}

let failures = 2;
const send = task(async ({ to, parts }: Email) => {
  seen.push(`send ${to} ${parts.join("+")}`);
  if (failures > 0) {
    failures -= 1;
    throw new Error("the server of the mail is away");
  }
}, { backoff: BACKOFF });

let running = 0;
let most = 0;
const gate = Promise.withResolvers<void>();
const slow = task(async (name: string) => {
  running += 1;
  most = Math.max(most, running);
  await gate.promise;
  running -= 1;
  seen.push(`slow ${name}`);
}, { concurrency: 2 });

const later = task(async (name: string) => {
  seen.push(name);
});

const never = task(async (_: i32) => {
  seen.push("never");
  throw new Error("it always fails");
}, { retries: 1, backoff: BACKOFF });

async function until(count: number): Promise<void> {
  while (seen.length < count) {
    await sleep(Duration.millis(1));
  }
}

function refused(make: () => void): string {
  try {
    make();
    return "made";
  } catch (error) {
    return error instanceof RangeError ? error.message : "another";
  }
}

export async function run(): Promise<string> {
  const email: Email = { to: "ana", parts: ["a"] };
  await send.enqueue(email);
  // The run has a copy of its own.
  email.parts.push("b");
  seen.push("enqueued");
  await until(4);

  await later.enqueue("late", { delay: Duration.millis(20) });
  await later.enqueue("soon");
  await until(6);

  for (const name of ["1", "2", "3"]) {
    await slow.enqueue(name, { key: name });
  }
  // The third one waits to start, and the first one does not.
  while (running < 2) {
    await sleep(Duration.millis(1));
  }
  await slow.enqueue("1", { key: "1" });
  await slow.enqueue("3", { key: "3" });
  gate.resolve();
  await until(10);
  seen.push(`${most} at once`);

  await never.enqueue(1);
  await until(13);
  await sleep(Duration.millis(5));
  seen.push(refused(() => task(async () => {}, { retries: -1 })));
  seen.push(refused(() => task(async () => {}, { concurrency: 0 })));
  return seen.join("\n");
}
