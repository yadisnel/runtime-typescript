// The links that an island writes (067 FR-001): `links.ts` follows them.
import type { StyleProperties } from "../style.ts";
import type { DomElement } from "./dom.ts";
import {
  attribute,
  type AttributeValue,
  child,
  close,
  type Element,
  element,
  on,
  open,
  type Place,
  style,
  truth,
  url,
} from "./elements.ts";
import { observe } from "./links.ts";
import { base } from "./router.ts";

/** The properties of `Link` that are no attributes of its `<a>`. */
const OWN = ["href", "prefetch", "replace", "scroll", "viewTransition", "children"];

export interface LinkProps {
  readonly href: string;
  readonly prefetch?: "viewport" | "hover" | "none";
  readonly replace?: boolean;
  readonly scroll?: boolean;
  readonly viewTransition?: boolean;
  readonly children?: Element;
  readonly [name: string]: unknown;
}

function howOf({ prefetch = "viewport", replace, scroll, viewTransition }: LinkProps): string {
  const all = [
    prefetch,
    replace === true && "replace",
    scroll === false && "keep",
    viewTransition === true && "transition",
  ];
  return all.filter((one) => one !== false).join(" ");
}

function put(link: Place, name: string, read: () => unknown): void {
  if (name.startsWith("on")) {
    on(link, name.slice(2).toLowerCase(), read as () => ((event: Event) => void) | undefined);
  } else if (name === "style") {
    style(link, read as () => string | StyleProperties | undefined);
  } else {
    const write = name.startsWith("aria-") ? truth : attribute;
    write(link, name === "className" ? "class" : name.toLowerCase(), read as () => AttributeValue);
  }
}

/** An `<a>` to a page of the program, which has what `std/ui/link.tsx` gives it on the server. */
export function Link(props: LinkProps): Element {
  return element((to) => {
    const link = open(to, "a");
    for (const name of Object.keys(props)) {
      if (!OWN.includes(name)) {
        put(link, name, () => props[name]);
      }
    }
    url(link, "href", () => base + props.href);
    attribute(link, "data-rt-link", () => howOf(props));
    child(link, () => props.children);
    close(link);
    observe(link.parent as DomElement);
  });
}
