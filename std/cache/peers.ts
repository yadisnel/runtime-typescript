// The tags that change in another process (066 FR-004). `rt:cache/redis` or `rt:cache/nats`, which an application whose
// `rt.toml` has `cache.backend` imports without a word, says how they come and go.
import { Bytes } from "../bytes/bytes.ts";
import { coreId, mapCores } from "../core/smp.ts";
import { run } from "../crypto/call.ts";
import { hkdf } from "../crypto/kdf.ts";
import { PROCESS_KEY } from "../crypto/native.ts";
import { error as report } from "../lang/console.ts";
import { i64 } from "../num/convert.ts";
import { Duration } from "../time/duration.ts";
import { sleep } from "../timer/mod.ts";
import { validate } from "../web/validated.ts";
import { detached } from "./native.ts";
import { change, changeAll, elsewhere } from "./tags.ts";

/** The channel of Redis and the subject of NATS where the processes of all the programs of a server say their changes. */
export const CHANNEL = "rt.cache.tags";
const ID_LENGTH = 16;
const FIRST_WAIT = 1;
const LONGEST_WAIT = 30;

/** What a process says to the others. */
interface Change {
  /** The process that says it, which gets it too. */
  from: string;
  tag: string;
  /** For how many nanoseconds more the old results are given, in digits: JSON has no whole numbers this long. */
  window: string;
}

let known: string | undefined;

/** A name for this process, the same on all its cores. */
function own(): string {
  known ??= hkdf(
    "sha256",
    run(PROCESS_KEY, [], []),
    Bytes.empty(),
    "rt:cache peers",
    ID_LENGTH,
  ).toHex();
  return known;
}

function written(tag: string, window: i64): string {
  const said: Change = { from: own(), tag, window: window.toString() };
  return JSON.stringify(said);
}

/** Does here what another process says. */
async function heard(text: string): Promise<void> {
  const { from, tag, window } = validate<Change>(JSON.parse(text));
  const left = i64.parse(window);
  if (from !== own()) {
    await mapCores(() => change(tag, left));
  }
}

/** Listens to the messages that `subscribe` gives. What it missed while nobody listened may be any tag. */
async function listen(subscribe: () => Promise<AsyncIterable<string>>): Promise<void> {
  let wait = FIRST_WAIT;
  while (true) {
    try {
      for await (const text of await subscribe()) {
        wait = FIRST_WAIT;
        await heard(text);
      }
    } catch (error) {
      report(error);
    }
    await mapCores(() => changeAll());
    await sleep(Duration.seconds(wait));
    wait = Math.min(wait * 2, LONGEST_WAIT);
  }
}

/** Joins the processes that share a server. One core listens for all. */
export function join(
  publish: (text: string) => Promise<void>,
  subscribe: () => Promise<AsyncIterable<string>>,
): void {
  elsewhere.push((tag, window) => publish(written(tag, window)));
  if (coreId() === 0) {
    detached(listen(subscribe));
  }
}
