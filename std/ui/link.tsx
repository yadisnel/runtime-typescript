// The links between the pages of the program (067 FR-001, FR-003, FR-005).
import type { TypedHref } from "./href.ts";
import { type Element, Html } from "./html.ts";
import type { JSX } from "./jsx-runtime.ts";
import { BASE_PATH, ROUTER } from "./routes.ts";

/** When the page of a link is loaded before anybody follows it. */
export type LinkPrefetch = "viewport" | "hover" | "none";

export interface LinkProps extends Omit<JSX.AnchorHTMLAttributes, "href"> {
  /** An address of the program, without the `base_path` of `rt.toml`. */
  href: TypedHref;
  /** By default, `viewport`. */
  prefetch?: LinkPrefetch;
  /** Whether the page takes the place of this one in the history. */
  replace?: boolean;
  /** Whether the page is seen from its beginning, which is so by default. */
  scroll?: boolean;
  /** Whether the browser shows the change as a transition, where it has them. */
  viewTransition?: boolean;
}

/** A link to a page of the program: an `<a>`, whose `data-rt-link` tells the client router what to do with it. */
export function Link({
  href,
  prefetch = "viewport",
  replace = false,
  scroll = true,
  viewTransition = false,
  children,
  ...rest
}: LinkProps): Element {
  const how = [
    prefetch,
    replace ? "replace" : "",
    scroll ? "" : "keep",
    viewTransition ? "transition" : "",
  ].filter((one) => one !== "");
  return new Html((to) => {
    if (ROUTER !== "" && to.page.ctx !== null) {
      to.page.script(ROUTER);
    }
    to.element(<a {...rest} href={BASE_PATH + href} data-rt-link={how.join(" ")}>{children}</a>);
  });
}
