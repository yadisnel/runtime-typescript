// The elements of the head that components give.
import { type AttributeValue, attribute } from "./elements.ts";
import { type Element, Html, TITLE } from "./html.ts";
import type { JSX } from "./jsx-runtime.ts";

/** A `meta` with one of these takes the place of the earlier one with the same. */
const KEYS = ["charset", "name", "property"];

/**
 * Puts what is inside in the head of the document.
 * @example
 * ```ts
 * const page = <main><Head><link rel="icon" href="/icon.svg" /></Head><p>Hello</p></main>;
 * ```
 */
export function Head(props: { children: Element }): Element {
  return new Html((to) => {
    const content = to.inner(to.scope);
    content.element(props.children);
    to.page.keep("", content);
    to.wait(content.waiting);
  });
}

/**
 * The title of the document: that of the last one that is rendered.
 * @example
 * ```ts
 * const page = <main><Title>Orders</Title><p>No orders</p></main>;
 * ```
 */
export function Title(props: { children: Element }): Element {
  return new Html((to) => {
    const content = to.inner(to.scope);
    content.raw("<title>");
    content.element(props.children);
    content.raw("</title>");
    to.page.keep(TITLE, content);
    to.wait(content.waiting);
  });
}

/**
 * A `meta` of the head.
 * @example
 * ```ts
 * const page = <main><Meta name="description" content="A shop" /><p>Hello</p></main>;
 * ```
 */
export function Meta(props: JSX.MetaHTMLAttributes): Element {
  const { charset, content, httpEquiv, media, name, property, id } = props;
  return metaOf([
    ["charset", charset],
    ["name", name],
    ["property", property],
    ["http-equiv", httpEquiv],
    ["content", content],
    ["media", media],
    ["id", id],
  ]);
}

/** A `meta` of the head with these attributes. */
function metaOf(attributes: readonly [name: string, value: AttributeValue][]): Element {
  return new Html((to) => {
    const content = to.inner(to.scope);
    content.raw("<meta");
    for (const [name, value] of attributes) {
      attribute(content, name, value);
    }
    content.raw(">");
    const key = attributes.find(([name, value]) =>
      KEYS.includes(name) && value !== null && value !== undefined);
    // Two for the light and the dark scheme have the same name.
    const media = attributes.find(([name]) => name === "media")?.[1] ?? "";
    to.page.keep(key === undefined ? "" : `${key[0]}=${String(key[1])} ${String(media)}`, content);
  });
}
