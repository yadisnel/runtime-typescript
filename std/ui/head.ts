// The elements of the head that components give (042 FR-005).
import { type AttributeValue, attribute } from "./elements.ts";
import { type Element, Html } from "./html.ts";
import type { JSX } from "./jsx-runtime.ts";

/** A `meta` with one of these takes the place of the earlier one with the same. */
const KEYS = ["charset", "name", "property"];

/** Puts what is inside in the head of the document. */
export function Head(props: { children: Element }): Element {
  return new Html((to) => {
    const content = to.inner(to.scope);
    content.element(props.children);
    to.page.keep("", content);
    to.wait(content.waiting);
  });
}

/** The title of the document: that of the last one that is rendered. */
export function Title(props: { children: Element }): Element {
  return new Html((to) => {
    const content = to.inner(to.scope);
    content.element(props.children);
    to.page.title = content;
    to.wait(content.waiting);
  });
}

/** A `meta` of the head. */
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
    to.page.keep(key === undefined ? "" : `${key[0]}=${String(key[1])}`, content);
  });
}
