import { Bytes } from "rt:bytes";
import { type Ctx, HttpError } from "rt:http";

import { NO_SCOPE } from "../../../../../../../lib/names.ts";
import { forbidden } from "../../../../../../../server/problems.ts";
import { type Place, publish } from "../../../../../../../server/publish.ts";
import { authorize, caller } from "../../../../../../../server/tokens.ts";

const ACCEPTED = 202;
const UNSUPPORTED = 415;
const ARCHIVE_TYPE = "application/zstd";

/** Takes the archive of a new version. */
export async function PUT(ctx: Ctx<Place>): Promise<Response> {
  const { params } = ctx;
  const who = await caller(ctx);
  if (params.scope === NO_SCOPE) {
    throw forbidden("the registry takes only packages with a scope");
  }
  authorize(who, "publish", params.scope, params.name);
  if (ctx.headers.get("content-type") !== ARCHIVE_TYPE) {
    throw new HttpError(UNSUPPORTED, `the body of a version is ${ARCHIVE_TYPE}`);
  }
  const checksum = await publish(params, Bytes.from(await ctx.req.bytes()), who);
  return ctx.json({ checksum }, { status: ACCEPTED });
}
