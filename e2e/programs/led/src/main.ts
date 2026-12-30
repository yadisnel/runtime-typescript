// A job of every minute, whose processes meet where `jobs.leader` says (044 FR-020). `/seen` has the runs that this process
// began, each with its time and its attempt. With `STUCK` no run ends, until somebody asks for `/free`.
import { env } from "rt:config";
import { type JobContext, schedule } from "rt:http";
import { postgres } from "rt:postgres";
import { useDatabase } from "rt:sql";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const address = env.get("DATABASE_URL");
if (address !== undefined) {
  useDatabase(postgres.connect(address));
}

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
  fetch(request: Request): Response {
    if (new URL(request.url).pathname === "/free") {
      isStuck = false;
    }
    return new Response(seen.join("\n"));
  },
};
