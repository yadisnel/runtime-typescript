import type { Ctx } from "rt:http";

import { redeem } from "../../../../server/devices.ts";
import { BAD_REQUEST, NOT_STORED } from "../../../../server/problems.ts";

/** The question of RFC 8628 (section 3.4). */
interface Question {
  grant_type: "urn:ietf:params:oauth:grant-type:device_code";
  device_code: string;
  client_id: "rt";
}

export async function POST(ctx: Ctx): Promise<Response> {
  const { device_code } = await ctx.body<Question>();
  const given = await redeem(device_code);
  return "token" in given
    ? ctx.json({ access_token: given.token, token_type: "Bearer" }, { headers: NOT_STORED })
    : ctx.json({ error: given.error }, { status: BAD_REQUEST, headers: NOT_STORED });
}
