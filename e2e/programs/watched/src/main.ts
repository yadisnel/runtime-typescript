// A watch of a folder: what it tells, and its end when its signal is aborted while it waits.
import { coreId } from "rt:core";
import { path, tempDir, watch, writeText } from "rt:fs";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const SHORT = Duration.millis(20);

/** The first event of a folder where files appear until there is one: the watch starts a moment after it is asked for. */
async function first(folder: string): Promise<string> {
  let seen = "";
  const looking = (async (): Promise<void> => {
    for await (const event of watch(folder)) {
      seen = `${event.kind} ${path.dirname(event.path) === folder}`;
      return;
    }
  })();
  for (let at = 0; seen === ""; at += 1) {
    await writeText(path.join(folder, `file-${at}`), "");
    await sleep(SHORT);
  }
  await looking;
  return seen;
}

/** Why the loop of a folder where nothing happens ends. */
async function stopped(folder: string): Promise<string> {
  const stop = new AbortController();
  const waiting = (async (): Promise<string> => {
    try {
      for await (const _ of watch(folder, { signal: stop.signal })) {
        return "an event";
      }
      return "the end";
    } catch (error) {
      return error instanceof RangeError ? error.message : "another error";
    }
  })();
  await sleep(Duration.millis(200));
  stop.abort(new RangeError("enough"));
  return await waiting;
}

if (coreId() === 0) {
  await using busy = await tempDir("rt-watched-");
  await using still = await tempDir("rt-watched-");
  console.log(await first(busy.path));
  console.log(await stopped(still.path));
}
