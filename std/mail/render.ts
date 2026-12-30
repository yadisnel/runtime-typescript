// `mail.render` (050 FR-004): the two bodies of a message from its template.

import type { Component } from "../ui/control.ts";
import { waiting } from "../ui/html.ts";
import { renderToString } from "../ui/render.ts";
import { inlined } from "./inline.ts";
import { textOf } from "./text.ts";

/** The bodies that `mail.render` gives, for the `html` and the `text` of a message. */
interface Bodies {
  html: string;
  text: string;
}

/**
 * The HTML of a message, with the rules of its `style` elements in each element, and its text.
 * @example
 * ```ts
 * function Reset({ url }: { url: string }) {
 *   return <mail.Email><mail.Button href={url}>Choose a password</mail.Button></mail.Email>;
 * }
 * const { text } = await mail.render(Reset, { url: "https://example.com/reset" });
 * console.log(text); // Choose a password (https://example.com/reset)
 * ```
 */
export async function render<P>(template: Component<P>, props: P): Promise<Bodies> {
  const html = inlined(await renderToString(waiting(template(props))));
  return { html, text: textOf(html) };
}
