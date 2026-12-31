// A job of every minute, whose processes meet where `jobs.leader` says. `/seen` has the runs that this process
// began, each with its time and its attempt. With `STUCK` no run ends, until somebody asks for `/free`.
import { env } from "rt:config";
import { mapCores } from "rt:core";
import { type JobContext, schedule } from "rt:http";
import { postgres } from "rt:postgres";
import { useDatabase } from "rt:sql";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const address = env.get("DATABASE_URL");
if (address !== undefined) {
  useDatabase(postgres.connect(address));
}

// The core that does the runs is another one than that of some requests, so these ask all of them.
const seen: string[] = [];
let isStuck = env.get("STUCK") !== undefined;

schedule("tick", "* * * * *", async ({ scheduledAt, attempt, signal, log }: JobContext) => {
  seen.push(`${scheduledAt} ${attempt}`);
  while (isStuck) {
    await sleep(Duration.millis(50));
  }
  log.info("the run ends", { isAborted: signal.aborted });
});

export default {
  async fetch(request: Request): Promise<Response> {
    if (new URL(request.url).pathname === "/free") {
      await mapCores(() => {
        isStuck = false;
        return 0;
      });
    }
    const runs = await mapCores(() => seen.join("\n"));
    return new Response(runs.filter((text) => text !== "").join("\n"));
  },
};
