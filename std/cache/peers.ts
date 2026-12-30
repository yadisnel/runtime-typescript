// The tags that change in another process (066 FR-004). `rt:cache/redis` or `rt:cache/nats`, which an application whose
// `rt.toml` has `cache.backend` imports without a word, says how they come and go.
import { Bytes } from "../bytes/bytes.ts";
import { type ChannelBackend, listen } from "../core/backend.ts";
import { coreId, mapCores } from "../core/smp.ts";
import { run } from "../crypto/call.ts";
import { hkdf } from "../crypto/kdf.ts";
import { PROCESS_KEY } from "../crypto/native.ts";
import { detached } from "./native.ts";
import { change, changeAll, elsewhere } from "./tags.ts";

const CHANNEL = "cache.tags";
const ID_LENGTH = 16;

/** What a process says to the others. */
export interface Change {
  /** The process that says it, which gets it too. */
  from: string;
  tag: string;
  /** For how many nanoseconds more the old results are given. */
  window: i64;
}

/** Joins the processes that share a server. One core listens for all. */
export function join(backend: ChannelBackend<Change>): void {
  // The same on all the cores of the process.
  const own = hkdf(
    "sha256",
    run(PROCESS_KEY, [], []),
    Bytes.empty(),
    "rt:cache peers",
    ID_LENGTH,
  ).toHex();
  elsewhere.push((tag, window) => backend.publish(CHANNEL, { from: own, tag, window }));
  if (coreId() !== 0) {
    return;
  }
  const heard = async ({ from, tag, window }: Change): Promise<void> => {
    if (from !== own) {
      await mapCores(() => change(tag, window));
    }
  };
  // What it missed while nobody listened may be any tag.
  detached(listen(backend, CHANNEL, heard, async () => {
      await mapCores(() => changeAll());
    }));
}
