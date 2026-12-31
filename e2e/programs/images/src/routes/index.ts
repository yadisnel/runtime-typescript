import { Bytes } from "rt:bytes";

import { bucket } from "../bucket.ts";

const DRAWING =
  "iVBORw0KGgoAAAANSUhEUgAAAAgAAAAECAIAAAA8r+mnAAAAFElEQVR42mP4z8AAR0jM/wzUkwAAOn4f4diWpaUAAAAASUVORK5CYII=";

/** Puts a drawing in the bucket. */
export const POST = async (): Promise<Response> => {
  await bucket.put("drawing", Bytes.from(Uint8Array.fromBase64(DRAWING)));
  return new Response("kept");
};
