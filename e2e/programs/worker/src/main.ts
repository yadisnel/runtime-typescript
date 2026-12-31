// A program without a server that never ends by itself: a timer repeats, and its start may wait for ever.
import { args } from "rt:cli";
import { onStart, onStop } from "rt:http";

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
