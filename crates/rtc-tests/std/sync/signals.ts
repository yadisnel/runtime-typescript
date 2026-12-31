import { AsyncLock, Notify, Semaphore, select } from "rt:sync";

const lines: string[] = [];

async function turns(count: number): Promise<void> {
  for (let i = 0; i < count; i += 1) {
    await undefined;
  }
}

/** Notes how `task` ends. */
async function noted(name: string, task: Promise<unknown>): Promise<void> {
  try {
    await task;
    lines.push(`${name} ok`);
  } catch (error) {
    lines.push(`${name} ${error instanceof Error ? error.message : "no error"}`);
  }
}

async function semaphore(): Promise<void> {
  const permits = new Semaphore(3);
  const held = await permits.acquire(2);
  const stop = new AbortController();
  // The large request goes first and keeps the small one waiting until it leaves.
  const large = noted("large", permits.acquire(3, stop.signal));
  const small = noted("small", permits.acquire(1));
  await turns(5);
  lines.push(`before ${permits.available}`);
  stop.abort(new Error("stopped"));
  await Promise.all([large, small]);
  lines.push(`after ${permits.available}`);
  held.release();
  await noted("aborted before", permits.acquire(1, stop.signal));
  lines.push(`free ${permits.available}`);
}

/** The permit was given when the signal aborts: it is not lost. */
async function given(): Promise<void> {
  const permits = new Semaphore(1);
  const held = await permits.acquire();
  const stop = new AbortController();
  const next = permits.acquire(1, stop.signal);
  await turns(3);
  held.release();
  stop.abort(new Error("late"));
  const permit = await next;
  lines.push(`given ${permits.available}`);
  permit.release();
  lines.push(`back ${permits.available}`);
}

async function lock(): Promise<void> {
  const door = new AsyncLock();
  const guard = await door.lock();
  const stop = new AbortController();
  const waiting = noted("lock", door.lock(stop.signal));
  await turns(3);
  stop.abort(new Error("no door"));
  await waiting;
  guard.release();
  lines.push(`locked ${door.locked}`);
}

async function notify(): Promise<void> {
  const bell = new Notify();
  const stop = new AbortController();
  const gone = noted("gone", bell.wait(stop.signal));
  const other = noted("other", bell.wait());
  await turns(3);
  stop.abort(new Error("left"));
  // The one that left does not take it.
  bell.notifyOne();
  await Promise.all([gone, other]);
}

async function selects(): Promise<void> {
  const stop = new AbortController();
  const never = Promise.withResolvers<number>().promise;
  const waiting = noted("select", select({ never }, stop.signal));
  await turns(3);
  stop.abort(new Error("enough"));
  await waiting;
  await noted("select late", select({ now: Promise.resolve(1) }, stop.signal));
  const open = new AbortController();
  const first = await select({ now: Promise.resolve(2) }, open.signal);
  open.abort(new Error("after"));
  lines.push(`${first.key} ${first.value}`);
  const last = new AbortController();
  const nothing = noted("select nothing", select({}, last.signal));
  await turns(3);
  last.abort(new Error("the end"));
  await nothing;
}

export async function run(): Promise<string> {
  await semaphore();
  await given();
  await lock();
  await notify();
  await selects();
  return lines.join("\n");
}
