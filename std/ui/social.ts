// The images that a program draws from the elements of a page (068 FR-005), over `crates/rt-std-og`.

import { type Bytes, bytesOver } from "../bytes/bytes.ts";
import { Call } from "../lang/calls.ts";
import { i64 } from "../num/convert.ts";
import type { FontAsset } from "./assets.tsx";
import type { Element } from "./html.ts";
import { socialModule } from "./native.ts";
import { renderToString } from "./render.ts";

/** The size of the image of an `ImageResponse`, and the fonts of its text. */
export interface ImageResponseOptions {
  width: i32;
  height: i32;
  /** The fonts of the text, by preference for the characters that the one of the style does not have. */
  fonts?: FontAsset[];
}

/** The number of the operation in `calls.rs`. */
const DRAW: i64 = 0;
const PNG = "image/png";

/** The PNG of `element`, which is as large as the image. */
export async function drawnImage(element: Element, options: ImageResponseOptions): Promise<Bytes> {
  const html = await renderToString(element);
  const call = new Call(socialModule(), DRAW)
    .number(i64(options.width))
    .number(i64(options.height))
    .text(html);
  for (const { family, url } of options.fonts ?? []) {
    call.text(family).text(url);
  }
  await call.start();
  if (call.hasFailed) {
    const error = new TypeError(call.textAt(0));
    call.end();
    throw error;
  }
  const image = bytesOver({ bytes: call.bytesAt(0), start: 0, length: call.numberAt(0) });
  call.end();
  return image;
}

/**
 * An answer with the PNG of `element`, for a route that makes a social image.
 * @example
 * ```ts
 * export async function GET(): Promise<Response> {
 *   const card = <div style={{ display: "flex", background: "white" }} />;
 *   return await ImageResponse(card, { width: 1200, height: 630 });
 * }
 * ```
 */
export async function ImageResponse(element: Element, options: ImageResponseOptions): Promise<
  Response
> {
  const image = await drawnImage(element, options);
  return new Response(image.toUint8Array(), { headers: { "content-type": PNG } });
}
