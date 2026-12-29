import { AsyncLock, type Permit, Semaphore } from "rt:sync";

const lines: string[] = [];

async function turns(count: number): Promise<void> {
  for (let i = 0; i < count; i += 1) {
    await undefined;
  }
}

function codeOf(make: () => unknown): string {
  try {
    make();
    return "none";
  } catch (error) {
    return error instanceof RangeError ? `${error.code}` : "no error";
  }
}

async function rejection<T>(task: Promise<T>): Promise<string> {
  try {
    await task;
    return "none";
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code ?? error.message}` : "no error";
  }
}

/** Runs many tasks under a semaphore, and gives the most that ran at once. */
async function most(tasks: number, semaphore: Semaphore): Promise<number> {
  let running = 0;
  let highest = 0;
  const all: Promise<number>[] = [];
  for (let i = 0; i < tasks; i += 1) {
    all.push(semaphore.withPermit(async () => {
      running += 1;
      highest = Math.max(highest, running);
      await turns(i % 5);
      running -= 1;
      return i;
    }));
  }
  const given = await Promise.all(all);
  return given.every((value, at) => value === at) ? highest : -1;
}

/** Who asks for many permits is not passed by those that ask for few. */
async function inOrder(): Promise<void> {
  const semaphore = new Semaphore(3);
  const log: string[] = [];
  const take = async (name: string, permits: i32): Promise<Permit> => {
    const permit = await semaphore.acquire(permits);
    log.push(name);
    return permit;
  };
  const first = await take("first", 2);
  const large = take("large", 3);
  const small = take("small", 1);
  await turns(20);
  lines.push(`${log.join(",")} ${semaphore.available} ${semaphore.tryAcquire() === null}`);
  first.release();
  first.release();
  await turns(20);
  lines.push(`${log.join(",")} ${semaphore.available}`);
  (await large).release();
  const last = await small;
  lines.push(`${log.join(",")} ${semaphore.available}`);
  last.release();
  lines.push(`${semaphore.available}`);
}

async function scoped(): Promise<void> {
  const semaphore = new Semaphore(2);
  {
    using permit = await semaphore.acquire(2);
    lines.push(`${semaphore.available} ${permit === null}`);
  }
  lines.push(`${semaphore.available}`);
  const failing = semaphore.withPermit(async (): Promise<number> => {
    throw new Error("inside");
  });
  lines.push(`${await rejection(failing)} ${semaphore.available}`);
}

async function wrong(): Promise<void> {
  const semaphore = new Semaphore(2);
  lines.push(`${codeOf(() => new Semaphore(0))} ${codeOf(() => semaphore.tryAcquire(3))}`);
  lines.push(`${await rejection(semaphore.acquire(0))} ${await rejection(semaphore.acquire(3))}`);
}

async function locked(): Promise<void> {
  const lock = new AsyncLock();
  let balance = 0;
  const add = async (): Promise<void> => {
    using _guard = await lock.lock();
    const before = balance;
    await turns(3);
    balance = before + 1;
  };
  const all: Promise<void>[] = [];
  for (let i = 0; i < 50; i += 1) {
    all.push(add());
  }
  lines.push(`${lock.locked} ${lock.tryLock() === null}`);
  await Promise.all(all);
  lines.push(`${balance} ${lock.locked}`);
  const guard = lock.tryLock();
  lines.push(`${guard !== null} ${lock.locked}`);
  guard?.release();
  lines.push(`${await lock.withLock(async () => `with ${lock.locked}`)} ${lock.locked}`);
}

export async function run(): Promise<string> {
  lines.push(`${await most(200, new Semaphore(10))} ${await most(5, new Semaphore(10))}`);
  await inOrder();
  await scoped();
  await wrong();
  await locked();
  return lines.join("\n");
}
