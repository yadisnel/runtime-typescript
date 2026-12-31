// A job of every minute, whose processes meet where `jobs.leader` says. `/seen` has the runs that this process
// began, each with its time and its attempt. With `STUCK` no run ends, until somebody asks for `/free`.
//
// With `START`, some seconds since the epoch, the job is `JOB`, of every five minutes, and the clock of the process stays
// at that time until somebody asks for `/clock?to=<seconds since the epoch>`.
import { env } from "rt:config";
import { mapCores } from "rt:core";
import { type JobContext, schedule } from "rt:http";
import { i64 } from "rt:num";
import { postgres } from "rt:postgres";
import { useDatabase } from "rt:sql";
import { mockClock } from "rt:test";
import { Duration, Timestamp } from "rt:time";
import { sleep } from "rt:timer";

const address = env.get("DATABASE_URL");
if (address !== undefined) {
  useDatabase(postgres.connect(address));
}

// The core that does the runs is another one than that of some requests, so these ask all of them.
const seen: string[] = [];
let isStuck = env.get("STUCK") !== undefined;

function timeOf(seconds: string): Timestamp {
  return Timestamp.fromEpochSeconds(i64.parse(seconds));
}

async function tick({ scheduledAt, attempt, signal, log }: JobContext): Promise<void> {
  seen.push(`${scheduledAt} ${attempt}`);
  while (isStuck) {
    await sleep(Duration.millis(50));
  }
  log.info("the run ends", { isAborted: signal.aborted });
}

const start = env.get("START");
const clock = start === undefined ? undefined : mockClock(timeOf(start));
if (clock === undefined) {
  schedule("tick", "* * * * *", tick);
} else {
  schedule(env.get("JOB") ?? "day", "*/5 * * * *", tick);
}

export default {
  async fetch(request: Request): Promise<Response> {
    const { pathname, searchParams } = new URL(request.url);
    if (pathname === "/free") {
      await mapCores(() => {
        isStuck = false;
        return 0;
      });
    }
    if (pathname === "/clock") {
      await clock?.set(timeOf(searchParams.get("to") ?? ""));
    }
    const runs = await mapCores(() => seen.join("\n"));
    return new Response(runs.filter((text) => text !== "").join("\n"));
  },
};
