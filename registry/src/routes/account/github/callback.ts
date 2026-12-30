import { OAuthError } from "rt:auth";
import type { Ctx } from "rt:http";

import {
  accountOf,
  githubClient,
  returnPage,
  signIn,
  verifiedEmail,
} from "../../../server/accounts.ts";
import { badRequest } from "../../../server/problems.ts";

const SEE_OTHER = 303;

/** Where GitHub sends the person back. Their second factor comes next, in their account. */
export async function GET(ctx: Ctx): Promise<Response> {
  try {
    const { profile, tokens } = await githubClient().callback(ctx);
    if (profile === undefined) {
      throw new Error("GitHub does not say who signed in");
    }
    const email = await verifiedEmail(tokens.accessToken);
    await signIn(ctx, await accountOf(profile, email));
  } catch (error) {
    if (error instanceof OAuthError) {
      throw badRequest("the sign-in with GitHub did not end: try again");
    }
    throw error;
  }
  return ctx.redirect(returnPage(ctx), SEE_OTHER);
}
