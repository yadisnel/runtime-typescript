// The head that the metadata of a page and of its layouts make (068 FR-002, FR-003). What `generateMetadata` gives late goes
// after the page has begun, which does not wait for it.
import { i32 } from "../num/convert.ts";
import type { Ctx } from "../web/context.ts";
import { HttpError } from "../web/http_error.ts";
import { mergedMetadata, type Metadata, type ResolvedMetadata } from "../web/metadata.ts";
import { metadataHead } from "../web/metadata_head.ts";
import { errorOf } from "./html.ts";
import type { Late } from "./render.ts";

type Outer = ResolvedMetadata | Promise<ResolvedMetadata>;

/** The metadata of a layout or of a page, from those of the layouts around it. */
export type Step = (parent: Outer) => Metadata | Promise<Metadata>;

const SERVER_ERROR: i32 = 500;

async function merged(outer: Outer, own: Metadata | Promise<Metadata>): Promise<ResolvedMetadata> {
  const [before, after] = await Promise.all([outer, own]);
  return mergedMetadata(before, after);
}

/** The size of a social image that says none. */
export const SOCIAL_SIZE: { width: number; height: number } = { width: 1200, height: 630 };

/** The metadata of the pages below the folder of an `opengraph-image.tsx`, whose image is at `pattern`. */
export function pictured(
  pattern: string,
  values: readonly string[],
  { width, height }: { width: number; height: number } = SOCIAL_SIZE,
): Metadata {
  const own = values[Symbol.iterator]();
  const url = pattern
    .split("/")
    .map((part) => part.startsWith(":") ? encodeURIComponent(own.next().value ?? "") : part)
    .join("/");
  const image = { url, width: i32(width), height: i32(height), type: "image/png" };
  return { openGraph: { images: [image] }, twitter: { images: [{ url }] } };
}

/** The metadata of a route, from its first layout to its page. Every step begins now. */
function resolved(steps: readonly Step[]): Outer {
  let outer: Outer = {};
  for (const step of steps) {
    const own = step(outer);
    outer = own instanceof Promise || outer instanceof Promise
      ? merged(outer, own)
      : mergedMetadata(outer, own);
  }
  return outer;
}

/** The head that `metadata` make. Without them, the page goes as it is: an error of the server is told. */
async function written(ctx: Ctx, metadata: Promise<ResolvedMetadata>, site: URL): Promise<string> {
  try {
    return metadataHead(await metadata, site);
  } catch (thrown) {
    const error = errorOf(thrown);
    if (!(error instanceof HttpError) || error.status >= SERVER_ERROR) {
      ctx.failed$(error);
    }
    return "";
  }
}

/** The head of the metadata that `steps` give: a text, or one that comes later. */
export function headOf(ctx: Ctx, steps: readonly Step[]): string | Late {
  if (steps.length === 0) {
    return "";
  }
  const site = new URL(ctx.url.origin);
  const metadata = resolved(steps);
  return metadata instanceof Promise
    ? { whole: written(ctx, metadata, site) }
    : metadataHead(metadata, site);
}
