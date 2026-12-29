// The policies of `schedule` (044 FR-019, FR-021, FR-022). The clock starts at 17:45:06 and goes on when all wait.
// @setting: jobs.storage=/tmp/rt-program/jobs
import { readText, remove } from "rt:fs";
import { type JobContext, schedule } from "rt:http";
import { Duration, Timestamp } from "rt:time";
import { sleep } from "rt:timer";

const lines: string[] = [];

function hour(time: Timestamp): string {
  return time.toString().slice(11, 19);
}

/** Notes what a run does, with its time in the schedule and the one of the clock. */
function note(job: string, ctx: JobContext, what: string): void {
  lines.push(`${job} ${hour(ctx.scheduledAt)} #${ctx.attempt} ${what} ${hour(Timestamp.now())}`);
}

/** A run that lasts longer than what there is between two of them. */
function long(job: string): (ctx: JobContext) => Promise<void> {
  return async (ctx) => {
    note(job, ctx, "starts");
    await sleep(Duration.seconds(90));
    note(job, ctx, "ends");
  };
}

/** A run that fails until its attempt `good`. */
function failing(job: string, good: i32): (ctx: JobContext) => Promise<void> {
  return async (ctx) => {
    note(job, ctx, "starts");
    if (ctx.attempt < good) {
      throw new TypeError(`not yet ${ctx.attempt}`);
    }
  };
}

schedule("skipped", "46-49 * * * *", long("skipped"));
schedule("queued", "46-48 * * * *", long("queued"), { overlap: "queue" });
schedule("beside", "46-47 * * * *", long("beside"), { overlap: "allow" });
schedule("retried", "46 * * * *", failing("retried", 3), { retries: 3 });
schedule("lost", "47 * * * *", failing("lost", 9), { retries: 1 });
schedule("stopped", "46 * * * *", async (ctx) => {
  ctx.signal.addEventListener("abort", () => note("stopped", ctx, "is told to stop"));
  await sleep(Duration.seconds(600), ctx.signal);
}, { timeout: Duration.seconds(10) });
schedule("stubborn", "46 * * * *", async (ctx) => {
  await sleep(Duration.seconds(20));
  note("stubborn", ctx, "ends all the same");
}, { timeout: Duration.seconds(10) });
schedule("logged", "46 * * * *", async (ctx) => {
  ctx.log.info("a run", { more: 1 });
});

/** What a call throws. */
function thrown(call: () => void): string {
  try {
    call();
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code ?? "-"} ${error.message}` : "no error";
  }
  return "nothing";
}

function wrong(): void {
  const nothing = async (): Promise<void> => {};
  const [bad, zone] = ["61 * * * *", "Europe/Nowhere"].map((text) => text.slice(0));
  lines.push(thrown(() => schedule("../up", "@daily", nothing)));
  lines.push(thrown(() => schedule("skipped", "@daily", nothing)));
  lines.push(thrown(() => schedule("bad", bad ?? "", nothing)));
  lines.push(thrown(() => schedule("zone", "@daily", nothing, { timezone: zone ?? "" })));
}

export async function run(): Promise<string> {
  wrong();
  await sleep(Duration.seconds(420));
  for (const job of ["skipped", "retried", "lost", "stopped"]) {
    lines.push(job, (await readText(`/tmp/rt-program/jobs/${job}.jsonl`)).trimEnd());
  }
  await remove("/tmp/rt-program", { recursive: true });
  return lines.join("\n");
}
