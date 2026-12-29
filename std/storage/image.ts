// The images of `rt:storage` (051 FR-004).

import { type Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import { i32, i64 } from "../num/convert.ts";
import { answered, PROBE, storageCall, TRANSFORM } from "./calls.ts";

type Fit = "cover" | "contain" | "inside";
type Format = "avif" | "webp" | "jpeg" | "png";

/** The number of each one is its place, as in `crates/rt-std-storage/src/image.rs`. */
const FITS: readonly Fit[] = ["cover", "contain", "inside"];
const FORMATS: readonly Format[] = ["avif", "webp", "jpeg", "png"];
/** What the operation takes for an option that nobody gave. */
const NONE: i64 = -1;

export interface TransformOptions {
  width?: i32;
  height?: i32;
  fit?: Fit;
  format?: Format;
  quality?: i32;
}

export interface ImageInfo {
  format: string;
  width: i32;
  height: i32;
}

/** A number that is not one below zero, which would be as one that nobody gave. */
function given(value: i32 | undefined): i64 {
  return value === undefined ? NONE : i64(value < 0 ? 0 : value);
}

function placeIn<T>(all: readonly T[], value: T | undefined): i64 {
  return value === undefined ? NONE : i64(all.indexOf(value));
}

/** Makes another file of an image. */
export async function transform(input: Bytes, options: TransformOptions): Promise<Bytes> {
  const call = await answered(
    storageCall(TRANSFORM)
      .number(given(options.width))
      .number(given(options.height))
      .number(placeIn(FITS, options.fit))
      .number(placeIn(FORMATS, options.format))
      .number(given(options.quality))
      .bytes(partOfAny(input)),
  );
  const file = bytesOver({ bytes: call.bytesAt(0), start: 0, length: call.numberAt(0) });
  call.end();
  return file;
}

/** The format of an image and the size with which it is seen, or `null` when it is none that is known. */
export function probe(input: Bytes): ImageInfo | null {
  const call = storageCall(PROBE).bytes(partOfAny(input));
  call.now();
  const format = call.textAt(0);
  const width = i32(call.numberAt(0));
  const height = i32(call.numberAt(1));
  call.end();
  return format === "" ? null : { format, width, height };
}
