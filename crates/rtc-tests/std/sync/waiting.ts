import { Notify, OnceCell } from "rt:sync";

const lines: string[] = [];

async function turns(count: number): Promise<void> {
  for (let i = 0; i < count; i += 1) {
    await undefined;
  }
}

async function messageOf<T>(task: Promise<T>): Promise<string> {
  try {
    return `${await task}`;
  } catch (error) {
    return error instanceof Error ? error.message : "no error";
  }
}

async function notified(): Promise<void> {
  const notify = new Notify();
  const log: string[] = [];
  const wait = async (name: string): Promise<void> => {
    await notify.wait();
    log.push(name);
  };
  const all = [wait("a"), wait("b"), wait("c"), wait("d")];
  notify.notifyOne();
  await turns(10);
  lines.push(log.join(""));
  notify.notifyAll();
  await Promise.all(all);
  lines.push(log.join(""));
  // Nothing is left of `notifyAll`, and one notification of the calls of `notifyOne`.
  notify.notifyOne();
  notify.notifyOne();
  await wait("e");
  const last = wait("f");
  await turns(10);
  lines.push(log.join(""));
  notify.notifyOne();
  await last;
  lines.push(log.join(""));
}

async function initialized(): Promise<void> {
  const cell = new OnceCell<number>();
  let calls = 0;
  const make = async (): Promise<number> => {
    calls += 1;
    await turns(5);
    return calls * 10;
  };
  const all = [cell.getOrInit(make), cell.getOrInit(make), cell.getOrInit(make)];
  lines.push(`${cell.get()} ${cell.set(7)}`);
  lines.push(`${(await Promise.all(all)).join(" ")} ${calls} ${cell.get()} ${cell.set(8)} ${await cell.getOrInit(make)}`);
}

async function failed(): Promise<void> {
  const cell = new OnceCell<string>();
  const fail = async (): Promise<string> => {
    await turns(2);
    throw new Error("no value");
  };
  const all = [cell.getOrInit(fail), cell.getOrInit(async () => "not called")];
  lines.push((await Promise.all(all.map((task) => messageOf(task)))).join(", "));
  const throwing = (): Promise<string> => {
    throw new Error("at once");
  };
  lines.push(await messageOf(cell.getOrInit(throwing)));
  lines.push(`${cell.get()} ${await cell.getOrInit(async () => "now")} ${cell.get()}`);
}

async function given(): Promise<void> {
  const cell = new OnceCell<string | undefined>();
  lines.push(`${cell.set(undefined)} ${cell.set("late")} ${await cell.getOrInit(async () => "late")}`);
}

export async function run(): Promise<string> {
  await notified();
  await initialized();
  await failed();
  await given();
  return lines.join("\n");
}
