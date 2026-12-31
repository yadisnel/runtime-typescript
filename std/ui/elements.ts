// What the calls that take the place of JSX call: `crates/rtc-types/src/jsx_calls.rs` writes them.
// @internal

import { writeComponent } from "./component.ts";
import { declaration, escapedValue, isAttribute, safeUrls, safeValue } from "./escape.ts";
import { type Element, Html, type Output } from "./html.ts";
import type { StyleProperties } from "./style.ts";

export { waiting } from "./html.ts";

export type AttributeValue = string | number | bigint | i64 | u64 | boolean | null | undefined;

/** What ends a `script` or a `style`, or starts it when an element comes after the text. */
const END = /<(?=\/|!--|!?-?$)/g;

export function element(write: (to: Output) => void): Html {
  return new Html(write);
}

export function raw(to: Output, html: string): void {
  to.raw(html);
}

export function child(to: Output, value: Element): void {
  to.open();
  to.element(value);
  to.close();
}

/**
 * Writes what is inside a `script` or a `style`, which has no entities: the texts that follow one another are one text,
 * and no text ends the element.
 */
export function rawChild(to: Output, value: Element): void {
  writeTexts(to, rawTexts(to, value, []));
}

function writeTexts(to: Output, texts: readonly string[]): void {
  to.raw(texts.join("").replace(END, "<\\"));
}

/** Writes `value` after `texts`, and gives the texts at its end, which are not written yet. */
function rawTexts(to: Output, value: Element, texts: readonly string[]): readonly string[] {
  if (value === null || value === undefined || typeof value === "boolean") {
    return texts;
  }
  if (value instanceof Html) {
    writeTexts(to, texts);
    to.element(value);
    return [];
  }
  if (typeof value !== "object") {
    return [...texts, String(value)];
  }
  let last = texts;
  for (const one of value) {
    last = rawTexts(to, one, last);
  }
  return last;
}

export function component(to: Output, call: () => Element): void {
  to.open();
  writeComponent(to, call);
  to.close();
}

/** Writes an attribute that `true` leaves without a value and `false` leaves out. */
export function attribute(to: Output, name: string, value: AttributeValue): void {
  if (value === null || value === undefined || value === false || !isAttribute(name)) {
    return;
  }
  to.raw(value === true ? ` ${name}` : ` ${name}="${escapedValue(String(value))}"`);
}

/** Writes an attribute whose `true` and `false` are texts. */
export function truth(to: Output, name: string, value: AttributeValue): void {
  attribute(to, name, typeof value === "boolean" ? String(value) : value);
}

/** Writes an attribute that holds a URL. */
export function url(to: Output, name: string, value: AttributeValue): void {
  attribute(to, name, typeof value === "string" ? safeValue(name, value) : value);
}

/** Writes an attribute that holds the URLs of an image, each with its size. */
export function urls(to: Output, name: string, value: AttributeValue): void {
  attribute(to, name, typeof value === "string" ? safeUrls(value) : value);
}

export function style(to: Output, value: string | StyleProperties | null | undefined): void {
  if (value === null || value === undefined || typeof value === "string") {
    attribute(to, "style", value);
    return;
  }
  const text = declarations(value);
  attribute(to, "style", text === "" ? null : text);
}

/** The text of a `style` that is an object. */
export function declarations(value: StyleProperties): string {
  let text = "";
  for (const [name, given] of Object.entries(value)) {
    if (given !== null && given !== undefined) {
      text += declaration(name, given);
    }
  }
  return text;
}

/** What a function of an island that loads a module with `import()` does on the server, where nothing calls it. */
export function absent(path: string): never {
  throw new Error(`import("${path}") works only in the browser, and the server called it`);
}
