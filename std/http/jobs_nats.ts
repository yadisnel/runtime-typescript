// The runs of the jobs between the processes that share a server of NATS (044 FR-020): `[jobs] leader = "nats"`.
// @internal

import { lead } from "../jobs/leader.ts";
import type { KvBucket } from "../nats/kv.ts";
import { usualServer } from "../nats/usual.ts";

const BUCKET = "rt_jobs";

async function bucket(): Promise<KvBucket> {
  return await (await usualServer()).jetstream().kv(BUCKET);
}

/** The key of something of a job. A dot separates the parts of a key, and none of them is empty. */
function keyOf(job: string, what: string): string {
  return `${job.replaceAll(".", "/")}.${what}`;
}

lead({
  read: async (job) => {
    const found = await (await bucket()).get(keyOf(job, "state"));
    return found === null ? undefined : { state: found.value.toString(), revision: found.revision };
  },
  write: async (job, state, revision) => {
    const [kept, key] = [await bucket(), keyOf(job, "state")];
    return await (revision === 0 ? kept.create(key, state) : kept.update(key, state, revision)) !==
      null;
  },
  record: async (job, place, line) => {
    await (await bucket()).put(keyOf(job, `runs.${place}`), line);
  },
  line: async (job, place) =>
    (await (await bucket()).get(keyOf(job, `runs.${place}`)))?.value.toString(),
});
