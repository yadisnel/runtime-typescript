import type { Ctx } from "rt:http";

import { publicKeys } from "../../server/keys.ts";

/** The public keys of the registry. Somebody who has a stale list asks again before they refuse a version. */
export async function GET(ctx: Ctx): Promise<Response> {
  const headers = [["cache-control", "public, max-age=300"]] satisfies [string, string][];
  return ctx.json({ keys: await publicKeys() }, { headers });
}
