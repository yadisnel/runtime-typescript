import type { Ctx } from "rt:http";

import { BAD_REQUEST, NOT_STORED } from "../../../../server/problems.ts";
import { WORKFLOW_SECONDS } from "../../../../server/tokens.ts";
import { exchange } from "../../../../server/workflows.ts";

/** The exchange of RFC 8693 (section 2.1). */
interface Question {
  grant_type: "urn:ietf:params:oauth:grant-type:token-exchange";
  subject_token: string;
  subject_token_type: "urn:ietf:params:oauth:token-type:jwt";
  resource: string;
}

const ACCESS_TOKEN = "urn:ietf:params:oauth:token-type:access_token";

export async function POST(ctx: Ctx): Promise<Response> {
  const { subject_token, resource } = await ctx.body<Question>();
  const given = await exchange(subject_token, resource);
  if ("error" in given) {
    const refused = { error: given.error, error_description: given.why };
    return ctx.json(refused, { status: BAD_REQUEST, headers: NOT_STORED });
  }
  const answer = {
    access_token: given.token,
    issued_token_type: ACCESS_TOKEN,
    token_type: "Bearer",
    expires_in: WORKFLOW_SECONDS,
  };
  return ctx.json(answer, { headers: NOT_STORED });
}
