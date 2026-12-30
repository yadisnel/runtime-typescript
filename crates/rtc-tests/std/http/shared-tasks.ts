// The runs of a task that the processes share (044 FR-010), with a server of the test. `e2e/tests/tasks.rs` has Redis and
// NATS.
// @std: http/lifecycle
// @std: http/shared_runs

import { Bytes } from "rt:bytes";
import { task } from "rt:http";
import { stopHooks } from "rt:http/lifecycle";
import { SharedRuns, taskName } from "rt:http/shared_runs";
import { redis } from "rt:redis";
import { Duration, Timestamp } from "rt:time";
import { sleep } from "rt:timer";

const lines: string[] = [];
const started = Timestamp.now();
const POLICY = { attempts: 3 as i32, backoff: Duration.seconds(1), concurrency: 2 as i32 };

function say(text: string): void {
  lines.push(`${Math.round(started.until(Timestamp.now()).totalSeconds())} s: ${text}`);
}

interface Kept {
  readonly data: string;
  attempt: i32;
}

/** The server: what was added, and what is said of each run. */
class Server {
  readonly #name: string;
  readonly #kept: Kept[] = [];
  /** How many times it does not hear that a run ended. */
  deaf: i32 = 0;
  keeps: i32 = 0;

  constructor(name: string) {
    this.#name = name;
  }

  async add(data: string, delay: Duration, key: string | undefined): Promise<void> {
    say(`${this.#name} gets a run, delay ${delay.totalSeconds()}, key ${key ?? "none"}`);
    this.leave(data, 0);
  }

  leave(data: string, attempts: i32): void {
    this.#kept.push({ data, attempt: attempts });
  }

  async *take(count: i32): AsyncIterable<
    {
      data: string;
      attempt: i32;
      keep: () => Promise<void>;
      end: () => Promise<void>;
      again: (delay: Duration) => Promise<void>;
    }
  > {
    for (const kept of this.#kept.splice(0, count)) {
      kept.attempt += 1;
      yield {
        data: kept.data,
        attempt: kept.attempt,
        keep: async () => {
          this.keeps += 1;
        },
        end: async () => {
          if (this.deaf > 0) {
            this.deaf -= 1;
            throw new Error("the server is away");
          }
          say(`${this.#name} ends a run after attempt ${kept.attempt}`);
        },
        again: async (delay) => {
          say(`${this.#name} waits ${delay.totalSeconds()} s`);
          await sleep(delay);
          this.#kept.push(kept);
        },
      };
    }
    await sleep(Duration.seconds(1));
  }
}

interface Order {
  id: i64;
  at: Date;
  parts: Bytes;
  note?: string;
}

/** Why there is no task with this name; no server is asked. */
function refused(name?: string): string {
  const queue = redis.connect("redis://127.0.0.1:1");
  try {
    task(async (_input: string) => {}, name === undefined ? { queue } : { queue, name });
    return "a task";
  } catch (error) {
    return error instanceof RangeError ? error.message : "another error";
  }
}

export async function run(): Promise<string> {
  const orders = new Server("orders");
  let failures = 1;
  const shipped = new SharedRuns<Order>(
    taskName("orders"),
    orders,
    async ({ id, at, parts, note }) => {
      if (failures > 0) {
        failures -= 1;
        throw new Error("the first attempt fails");
      }
      say(`order ${id} ${at.toISOString()} ${parts.toHex()} ${note}`);
    },
    POLICY,
  );
  await shipped.add(
    { id: 9_007_199_254_740_993, at: new Date(0), parts: Bytes.from([1, 255]) },
    Duration.seconds(5),
    "one",
  );
  await sleep(Duration.seconds(5));

  // One of another version of the program, and one whose process ended in the middle of each attempt.
  orders.leave("gaFhAQ==", 2);
  orders.leave("gaFhAQ==", 3);
  await sleep(Duration.seconds(3));

  const slow = new Server("slow");
  slow.deaf = 1;
  const long = new SharedRuns<string>(
    taskName("slow"),
    slow,
    async (name) => {
      say(`${name} starts`);
      await sleep(Duration.seconds(25));
      say(`${name} ends`);
    },
    POLICY,
  );
  for (const name of ["a", "b", "c"]) {
    await long.add(name);
  }
  await sleep(Duration.seconds(3));
  say("the process ends");
  await stopHooks(0);
  say(`the process ended, ${slow.keeps} words of its runs`);
  await long.add("d");
  await sleep(Duration.seconds(60));

  lines.push(refused(), refused("a b"), refused("orders"));
  return lines.join("\n");
}
