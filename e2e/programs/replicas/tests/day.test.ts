// A day of a job of every five minutes in one of three processes, each one with a clock that it moves. They move it at
// once: the server of the test answers a turn when the three have asked for it.
import { env } from "rt:config";
import { schedule } from "rt:http";
// The jobs of a test are its own, unless it says where they meet others.
import "rt:http/jobs_redis";
import { mockClock, test } from "rt:test";
import { Duration, Timestamp } from "rt:time";

const harness = env.get("HARNESS") ?? "";
const job = env.get("JOB") ?? "";
/** Ten seconds after midnight. */
const START: i64 = 1_798_675_210;
const RUNS = 288;
/** From ten seconds after a run to the next one, and how often a process looks at the run of another. */
const UNTIL_NEXT = Duration.seconds(290);
const LOOK = Duration.seconds(5);

async function tell(path: string): Promise<void> {
  const answer = await fetch(`${harness}${path}`);
  await answer.text();
}

test(
  "a day goes by",
  async () => {
    const clock = mockClock(Timestamp.fromEpochSeconds(START));
    schedule(job, "*/5 * * * *", async ({ scheduledAt, attempt }) => {
      await tell(`/ran/${scheduledAt.epochSeconds}/${attempt}`);
    });
    await tell("/turn/0");
    for (let run = 1; run <= RUNS; run += 1) {
      await clock.advance(UNTIL_NEXT);
      await tell(`/run/${run}`);
      // The two processes that did not get the run see that it has ended.
      await clock.advance(LOOK);
      await tell(`/turn/${run}`);
      await clock.advance(LOOK);
    }
  },
  { timeout: Duration.hours(48) },
);
