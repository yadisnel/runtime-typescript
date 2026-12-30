// The scripts of a page that are not of its islands (068 FR-006, FR-007): the data for search engines and what comes from
// other sites.
import { jsonLdText } from "../web/json_ld.ts";
import type { SchemaOrgThing } from "../web/schema_org.ts";
import { attribute, url } from "./elements.ts";
import { type Element, Html, type Output } from "./html.ts";

/** When a script runs. */
export type ScriptStrategy = "beforeInteractive" | "afterInteractive" | "lazyOnload" | "idle";

/** A script of a page, and when it runs. */
export interface ScriptProps {
  readonly src?: string;
  /** By default, `afterInteractive`. */
  readonly strategy?: ScriptStrategy;
  /** The hashes of Subresource Integrity that the file may have. */
  readonly integrity?: string;
  /** The code, for a script without `src`. */
  readonly children?: string;
}

/** A browser takes no notice of an `integrity` in which it knows no hash. */
const INTEGRITY = /^sha(?:256|384|512)-[\w+/-]+={0,2}(?:\s+sha(?:256|384|512)-[\w+/-]+={0,2})*$/;

/** What the parser of HTML looks for inside a script. */
const TAG = /(<\/?s)(cript)/gi;

/** In the script after a `template`: `r` puts what it has in the page, and `i` does it when the browser has nothing to do. */
const START =
  "{let s=document.currentScript,t=s.previousSibling,r=()=>{s.replaceWith(t.content);t.remove()}," +
  "i=()=>(self.requestIdleCallback||setTimeout)(r);";
const WHEN_READ = "document.readyState==\"loading\"?addEventListener(\"DOMContentLoaded\",r):r()}";
const WHEN_LOADED = "document.readyState==\"complete\"?i():addEventListener(\"load\",i)}";
const WHEN_IDLE = "i()}";

/**
 * A script with what `data` says for search engines.
 * @example
 * ```ts
 * const product = jsonLd({ "@context": "https://schema.org", "@type": "Product", name: "Red shoes" });
 * ```
 */
export function jsonLd<T extends SchemaOrgThing>(data: T): Element {
  const text = jsonLdText(data);
  return new Html((to) => to.raw(`<script type="application/ld+json">${text}</script>`));
}

function checked({ src, integrity, children }: ScriptProps): void {
  if ((src === undefined) === (children === undefined)) {
    throw new TypeError("A `Script` has either `src` or its code inside");
  }
  if (integrity === undefined) {
    return;
  }
  if (src === undefined) {
    throw new TypeError("Only a `Script` with `src` can have `integrity`");
  }
  if (!INTEGRITY.test(integrity)) {
    throw new TypeError(`\`${integrity}\` has no hash of Subresource Integrity`);
  }
}

function nonceOf(to: Output): string | null {
  const nonce = to.page.ctx?.cspNonce ?? "";
  return nonce === "" ? null : nonce;
}

function written(
  to: Output,
  { src, integrity, children = "" }: ScriptProps,
  isDeferred: boolean,
): void {
  to.raw("<script");
  url(to, "src", src);
  attribute(to, "defer", isDeferred);
  attribute(to, "integrity", integrity);
  // The hash of a file of another site is only looked at when the site lets the page read it.
  attribute(to, "crossorigin", integrity === undefined ? null : "anonymous");
  attribute(to, "nonce", nonceOf(to));
  to.raw(`>${children.replace(TAG, spelled)}</script>`);
}

/** The start of a tag with a letter written by its code, which means the same in a text of JavaScript. */
function spelled(_tag: string, start: string, rest: string): string {
  const code = start.endsWith("S") ? "\\u0053" : "\\u0073";
  return `${start.slice(0, -1)}${code}${rest}`;
}

/** Writes a script that runs when `when` says. */
function later(to: Output, props: ScriptProps, when: string): void {
  to.raw("<template>");
  written(to, props, false);
  to.raw("</template><script");
  attribute(to, "nonce", nonceOf(to));
  to.raw(`>${START}${when}</script>`);
}

/**
 * A script of another site, or the code of one, with the nonce of the policy of the page.
 * @example
 * ```ts
 * const page = <main><Script src="https://example.com/chat.js" strategy="lazyOnload" /></main>;
 * ```
 */
export function Script(props: ScriptProps): Element {
  checked(props);
  return new Html((to) => {
    switch (props.strategy ?? "afterInteractive") {
      case "beforeInteractive": {
        const content = to.inner(to.scope);
        written(content, props, false);
        to.page.keep("", content);
        break;
      }
      case "afterInteractive":
        if (props.src === undefined) {
          later(to, props, WHEN_READ);
        } else {
          written(to, props, true);
        }
        break;
      case "lazyOnload":
        later(to, props, WHEN_LOADED);
        break;
      case "idle":
        later(to, props, WHEN_IDLE);
        break;
    }
  });
}
