// The attributes that a component of the library gives to its element, whose names only the running program knows.
import type { StyleProperties } from "../style.ts";
import { attribute, type AttributeValue, on, type Place, style, truth } from "./elements.ts";

/** The attributes whose name in HTML is not that of the property in small letters. */
const NAMES: { readonly [property: string]: string } = {
  acceptCharset: "accept-charset",
  className: "class",
  htmlFor: "for",
};

/** Writes the property `name`, which `read` gives, in the element of `place`. */
export function attributeOf(place: Place, name: string, read: () => unknown): void {
  if (name.startsWith("on")) {
    on(place, name.slice(2).toLowerCase(), read as () => ((event: Event) => void) | undefined);
  } else if (name === "style") {
    style(place, read as () => string | StyleProperties | undefined);
  } else {
    const write = name.startsWith("aria-") ? truth : attribute;
    write(place, NAMES[name] ?? name.toLowerCase(), read as () => AttributeValue);
  }
}
