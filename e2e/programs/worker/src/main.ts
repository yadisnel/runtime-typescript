// A program without a server that never ends by itself: a timer repeats, and its start or its modules may wait for ever.
import { args } from "rt:cli";
import { onStart, onStop } from "rt:http";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const [kind] = args();

onStart(async () => {
  console.error("starting");
  if (kind === "stuck") {
    await new Promise<void>(() => {});
  }
  setInterval(() => {}, 20);
  console.error("working");
});
onStop(() => console.error("stopped"));

if (kind === "loop") {
  console.error("looping");
  while (true) {
    await sleep(Duration.hours(1));
  }
}
