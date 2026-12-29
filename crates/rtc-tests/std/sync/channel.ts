import { Channel } from "rt:sync";

const lines: string[] = [];

/** The code of the error of a promise, or `none`. */
async function codeOf<T>(task: Promise<T>): Promise<string> {
  try {
    await task;
    return "none";
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

async function turns(count: number): Promise<void> {
  for (let i = 0; i < count; i += 1) {
    await undefined;
  }
}

async function bounded(): Promise<void> {
  const channel = new Channel<string>(2);
  const log: string[] = [];
  const producer = async (): Promise<void> => {
    for (const letter of ["a", "b", "c", "d", "e"]) {
      await channel.send(letter);
      log.push(`sent ${letter}`);
    }
    channel.close();
  };
  const producing = producer();
  await turns(20);
  lines.push(`${channel.length} ${log.join(",")} ${channel.trySend("x")}`);
  lines.push(`${channel.tryRecv()} ${channel.length}`);
  await turns(20);
  lines.push(log.join(","));
  const rest: string[] = [];
  for await (const letter of channel) {
    rest.push(letter);
  }
  await producing;
  lines.push(`${rest.join("")} ${channel.closed} ${channel.length}`);
  lines.push(`${await channel.recv()} ${channel.tryRecv()} ${channel.trySend("y")} ${await codeOf(channel.send("z"))}`);
}

async function handOver(): Promise<void> {
  const channel = new Channel<number>();
  lines.push(`${channel.trySend(1)} ${channel.tryRecv()}`);
  let isSent = false;
  const sending = channel.send(2).then(() => {
    isSent = true;
  });
  await turns(20);
  lines.push(`${isSent} ${channel.length} ${channel.tryRecv()}`);
  await sending;
  const first = channel.recv();
  const second = channel.recv();
  lines.push(`${channel.trySend(3)} ${channel.trySend(4)} ${channel.trySend(5)}`);
  lines.push(`${await second} ${await first} ${isSent}`);
}

async function closing(): Promise<void> {
  const full = new Channel<number>(1);
  await full.send(1);
  const refused = [codeOf(full.send(2)), codeOf(full.send(3))];
  full.close();
  full.close();
  lines.push(`${(await Promise.all(refused)).join(" ")} ${await full.recv()} ${await full.recv()}`);
  const empty = new Channel<number>(1);
  const waiting = [empty.recv(), empty.recv()];
  empty.close();
  lines.push((await Promise.all(waiting)).map((value) => `${value}`).join(" "));
}

/** An `undefined` that was sent is a value: it does not end the walk. */
async function holes(): Promise<void> {
  const channel = new Channel<number | undefined>(4);
  for (const value of [1, undefined, 3]) {
    await channel.send(value);
  }
  channel.close();
  const seen: string[] = [];
  for await (const value of channel) {
    seen.push(`${value}`);
  }
  lines.push(seen.join(" "));
}

/** Two walks share the values, and every one arrives once and in order. */
async function shared(): Promise<void> {
  const channel = new Channel<number>(3);
  const walk = async (): Promise<number[]> => {
    const taken: number[] = [];
    for await (const value of channel) {
      taken.push(value);
    }
    return taken;
  };
  const walks = [walk(), walk()];
  for (let i = 0; i < 1000; i += 1) {
    await channel.send(i);
  }
  channel.close();
  const [one, other] = await Promise.all(walks);
  const isSorted = (values: readonly number[]): boolean =>
    values.every((value, at) => at === 0 || (values[at - 1] ?? 0) < value);
  const all = [...(one ?? []), ...(other ?? [])].sort((a, b) => a - b);
  lines.push(`${all.length} ${all.every((value, at) => value === at)} ${isSorted(one ?? [])} ${isSorted(other ?? [])}`);
}

function negative(): string {
  try {
    return `${new Channel<number>(-1).length}`;
  } catch (error) {
    return error instanceof RangeError ? `${error.code}` : "no error";
  }
}

export async function run(): Promise<string> {
  await bounded();
  await handOver();
  await closing();
  await holes();
  await shared();
  lines.push(negative());
  return lines.join("\n");
}
