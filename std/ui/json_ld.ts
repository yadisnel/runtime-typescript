// The structured data of a page (068 FR-006).
import { jsonLdText } from "../web/json_ld.ts";
import { type Element, Html } from "./html.ts";
import type { SchemaOrgThing } from "./schema_org.ts";

/** A `<script type="application/ld+json">` with `data`. A browser does not run it, so it needs no nonce. */
export function jsonLd<T extends SchemaOrgThing>(data: T): Element {
  const text = jsonLdText(data);
  return new Html((to) => {
    to.raw(`<script type="application/ld+json">${text}</script>`);
  });
}
