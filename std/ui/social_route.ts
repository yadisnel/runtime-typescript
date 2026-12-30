// What answers with the image of an `opengraph-image.tsx` of `src/routes/` (068 FR-005). Only the router uses it.
// @internal

import { cached } from "../cache/data.ts";
import { i32 } from "../num/convert.ts";
import type { Ctx } from "../web/context.ts";
import type { FontAsset } from "./assets.tsx";
import type { Element } from "./html.ts";
import { SOCIAL_SIZE } from "./page_head.ts";
import { drawnImage } from "./social.ts";

/** Five minutes, the time for which the default life of the cache asks nobody. */
const CACHE_CONTROL = "public, max-age=300";

/** What the file of the image exports besides the function that draws it. */
export interface Drawing {
  size?: { width: number; height: number };
  fonts?: FontAsset[];
}

/** The default export of `opengraph-image.tsx` as a handler. An image is made once for the parameters of its folder. */
export function socialImage<P extends object>(
  draw: (props: { params: P }) => Element | Promise<Element>,
  { size = SOCIAL_SIZE, fonts = [] }: Drawing,
): (ctx: Ctx<P>) => Promise<Response> {
  const options = { width: i32(size.width), height: i32(size.height), fonts };
  const image = cached(async (params: P) => await drawnImage(await draw({ params }), options));
  return async ({ params }) => {
    const bytes = await image(params);
    return new Response(bytes.toUint8Array(), {
      headers: [["content-type", "image/png"], ["cache-control", CACHE_CONTROL]],
    });
  };
}
