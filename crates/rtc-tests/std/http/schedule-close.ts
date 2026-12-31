// The end of a process whose jobs wait: for their next attempt, or for a run that another process does.
// @std: jobs/cron
// @std: jobs/job
// @std: jobs/leader

import { Cron } from "rt:jobs/cron";
import { Job, type JobContext } from "rt:jobs/job";
import { Leader, type Stored } from "rt:jobs/leader";
import { Duration, Timestamp } from "rt:time";
import { sleep } from "rt:timer";

const lines: string[] = [];
const started = Timestamp.now();

function say(text: string): void {
  lines.push(`${Math.round(started.until(Timestamp.now()).totalSeconds())} s: ${text}`);
}

/** What the processes share. It does not answer while it is away. */
class Server {
  isAway = false;
  #stored: Stored | undefined = undefined;

  async read(_job: string): Promise<Stored | undefined> {
    if (this.isAway) {
      throw new Error("no server");
    }
    return this.#stored;
  }

  async write(_job: string, state: string, revision: i64): Promise<boolean> {
    if ((this.#stored?.revision ?? 0) !== revision) {
      return false;
    }
    this.#stored = { state, revision: revision + 1 };
    return true;
  }

  async record(_job: string, _place: i64, line: string): Promise<void> {
    say(`recorded ${/"result":"([a-z]+)"/.exec(line)?.[1]}`);
  }

  async line(_job: string, _place: i64): Promise<string | undefined> {
    return undefined;
  }
}

function job(server: Server, run: (ctx: JobContext) => Promise<void>): Job {
  const leader = new Leader(server, "job");
  const policy = {
    overlap: "queue" as const,
    timeout: undefined,
    retries: 9 as i32,
    catchUp: "none" as const,
  };
  return new Job("job", new Cron("0 0 1 1 *", "UTC"), run, policy, leader, leader);
}

/** One that fails and waits for its next attempt. */
async function failing(): Promise<void> {
  const own = job(new Server(), async ({ attempt }) => {
    say(`attempt ${attempt}`);
    throw new Error("it fails");
  });
  const run = own.runNow();
  await sleep(Duration.seconds(5));
  await own.close();
  say("the one that failed is closed");
  await run;
}

/** Two processes with the same run: the one that waits for it ends, and does not do it when the other one leaves it. */
async function waiting(): Promise<void> {
  const server = new Server();
  const [first, second] = ["first", "second"].map((name) =>
    job(server, async () => {
      say(`${name} begins`);
      await sleep(Duration.seconds(40));
      say(`${name} ends`);
    })
  );
  if (first === undefined || second === undefined) {
    return;
  }
  const runs = [first.runNow(), second.runNow()];
  await sleep(Duration.seconds(12));
  await second.close();
  say("the one that waited is closed");
  await Promise.all(runs);
}

/** One whose server is away. */
async function away(): Promise<void> {
  const server = new Server();
  server.isAway = true;
  const own = job(server, async () => say("no run"));
  const run = own.runNow();
  await sleep(Duration.seconds(3));
  await own.close();
  say("the one without a server is closed");
  server.isAway = false;
  await run;
  await sleep(Duration.minutes(1));
}

export async function run(): Promise<string> {
  await failing();
  await waiting();
  await away();
  return lines.join("\n");
}
