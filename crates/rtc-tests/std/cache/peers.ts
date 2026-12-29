// The tags that change in another process (066 FR-004), with a channel that the test holds.
// @std: cache/peers
import { cached, revalidateTag } from "rt:cache";
import { type Change, join } from "rt:cache/peers";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const lines: string[] = [];
const sent: Change[] = [];
const given: Change[] = [];
let isLost = false;
let isDown = false;
let times = 0;

/** The messages of the channel, until the test loses the connection. */
async function* channel(): AsyncIterable<Change> {
  times += 1;
  while (!isLost) {
    const next = given.shift();
    if (next === undefined) {
      await sleep(Duration.millis(10));
    } else {
      yield next;
    }
  }
  isLost = false;
}

let version = 1;
const item = cached(async () => version, { tags: ["item"] });

/** What the reads give, the second one after the first has had the result made again. */
async function reads(): Promise<string> {
  const first = await item();
  await sleep(Duration.millis(1));
  return `${first} ${await item()}`;
}

export async function run(): Promise<string> {
  join({
    publish: async (_channel, change) => {
      if (isDown) {
        throw new Error("no server");
      }
      sent.push(change);
    },
    messages: () => channel(),
  });
  lines.push(await reads());

  version = 2;
  await revalidateTag("item");
  const [own] = sent;
  lines.push(`own ${await reads()}, ${sent.length} said`);

  // A process gets what it says too, and that changes nothing.
  version = 3;
  if (own !== undefined) {
    given.push(own);
  }
  await sleep(Duration.millis(50));
  lines.push(`back ${await reads()}`);

  given.push({ from: "another", tag: "item", window: 0 });
  await sleep(Duration.millis(50));
  lines.push(`another ${await reads()}`);

  // What changed while nobody listened is not known, so everything is asked for again.
  version = 4;
  isLost = true;
  await sleep(Duration.seconds(3));
  lines.push(`lost ${await reads()}, ${times} subscriptions`);

  // The change of this process does not wait for a server that is down.
  version = 5;
  isDown = true;
  await revalidateTag("item");
  lines.push(`down ${await reads()}`);
  return lines.join("\n");
}
