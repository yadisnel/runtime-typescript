// The pieces of the pages that show what the file of `SOURCE` has.
import { cachedComponent, cacheTag, connection } from "rt:cache";
import type { JSX } from "rt:ui";

import { TAG, text } from "./data.server.ts";

export const Stock = cachedComponent(
  async (): Promise<JSX.Element> => {
    cacheTag(TAG);
    const now = await text();
    return <p>{now}</p>;
  },
  { life: "hours" },
);

let visits = 0;

/** What each request has for itself. */
export async function Visit(): Promise<JSX.Element> {
  await connection();
  visits += 1;
  return <b>{`visit ${visits}`}</b>;
}
