// The end of a process with runs that wait (044 FR-010, 054): they run before it, and so do those that its hooks leave.
// @std: http/lifecycle
import { onStop, task } from "rt:http";
import { stopHooks } from "rt:http/lifecycle";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const lines: string[] = [];
let isOpen = true;

const write = task(
  async (name: string) => {
    await sleep(Duration.millis(10));
    lines.push(`${name}, ${isOpen ? "open" : "closed"}`);
  },
  { concurrency: 1 },
);

onStop(async () => {
  isOpen = false;
  await write.enqueue("left by a hook", { delay: Duration.hours(1) });
});

export async function run(): Promise<string> {
  await write.enqueue("one");
  await write.enqueue("two");
  await write.enqueue("in an hour", { delay: Duration.hours(1) });
  await stopHooks(0);
  lines.push("the process ends");
  return lines.join("\n");
}
