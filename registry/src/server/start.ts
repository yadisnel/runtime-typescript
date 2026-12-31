// What the registry does when it starts, and what it does from time to time.
import { onStart, schedule } from "rt:http";
import { sql } from "rt:sql";
import { Duration } from "rt:time";

import { settings } from "../config.ts";
import { next } from "../workers/builds.ts";
import "./database.ts";
import { enrol } from "./keys.ts";
import { site } from "./passkeys.ts";
import { targets } from "./sandbox.ts";

const BUILDS_TIME = Duration.hours(1);

onStart(async (core) => {
  // An address where no browser has passkeys stops the registry here, and not when somebody signs in.
  site();
  if (core === 0) {
    await enrol();
  }
});

/** Takes builds until there are none that wait. */
async function drain(): Promise<void> {
  const all = targets();
  if (all.length === 0) {
    return;
  }
  const lanes = Array.from(
    { length: settings().builder.slots * all.length },
    async () => {
      while (await next(all)) {
        // The next one.
      }
    },
  );
  await Promise.all(lanes);
}

schedule("builds", "* * * * *", drain, { overlap: "skip", timeout: BUILDS_TIME });

schedule("old-tokens", "17 3 * * *", async () => {
  await sql`delete from tokens where expires_at < now() - interval '30 days'`.exec();
  await sql`delete from device_codes where expires_at < now()`.exec();
});
