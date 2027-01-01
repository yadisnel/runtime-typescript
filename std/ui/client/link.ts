// The links that an island writes: `links.ts` follows them.
import { underBase } from "../../web/under_base.ts";
import { attributeOf } from "./attributes.ts";
import type { DomElement } from "./dom.ts";
import { attribute, child, close, type Element, element, open, url } from "./elements.ts";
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

/** An `<a>` to a page of the program, which has what `std/ui/link.tsx` gives it on the server. */
export function Link(props: LinkProps): Element {
  return element((to) => {
    const link = open(to, "a");
    for (const name of Object.keys(props)) {
      if (!OWN.includes(name)) {
        attributeOf(link, name, () => props[name]);
      }
    }
    url(link, "href", () => underBase(props.href, base));
    attribute(link, "data-rt-link", () => howOf(props));
    child(link, () => props.children);
    close(link);
    observe(link.parent as DomElement);
  });
}
