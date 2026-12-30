// What the links of a page do in the browser (067 FR-003, FR-004).
import { prefetch } from "./answers.ts";
import { document, type DomElement, IntersectionObserver, location } from "./dom.ts";

/** The links of `Link`. */
const LINK = "a[data-rt-link]";
const MAIN_BUTTON = 0;

/** What a link says of how to follow it. */
export interface Follow {
  readonly to: URL;
  readonly replace: boolean;
  readonly scroll: boolean;
  readonly transition: boolean;
}

/** The page of this site that `link` goes to in this tab; null for another thing. */
function pageOf(link: DomElement): URL | null {
  const target = link.getAttribute("target") ?? "";
  const to = new URL(link.getAttribute("href") ?? "", location.href);
  const isHere = to.origin === new URL(location.href).origin && !link.hasAttribute("download");
  return isHere && (target === "" || target === "_self") ? to : null;
}

function linkOf(event: Event): DomElement | null {
  return (event.target as DomElement | null)?.closest(LINK) ?? null;
}

/** How to follow the link that `event` is a click of; null when it is for the browser. */
export function followed(event: MouseEvent): Follow | null {
  const link = linkOf(event);
  const hasKey = event.ctrlKey || event.metaKey || event.shiftKey || event.altKey;
  if (link === null || event.defaultPrevented || event.button !== MAIN_BUTTON || hasKey) {
    return null;
  }
  const to = pageOf(link);
  const how = (link.getAttribute("data-rt-link") ?? "").split(" ");
  return to === null
    ? null
    : {
        to,
        replace: how.includes("replace"),
        scroll: !how.includes("keep"),
        transition: how.includes("transition"),
      };
}

const observer = new IntersectionObserver((seen) => {
  for (const { isIntersecting, target } of seen) {
    if (isIntersecting) {
      observer.unobserve(target);
      ahead(target);
    }
  }
});

/** Asks for the page of `link` before its click. */
function ahead(link: DomElement): void {
  const to = pageOf(link);
  // The page on the screen is here already.
  if (to !== null && to.href !== location.href) {
    prefetch(to);
  }
}

/** Follows the `prefetch` of the links of `content`. */
export function watch(content: DomElement): void {
  for (const link of content.querySelectorAll(`${LINK}[data-rt-link^=viewport]`)) {
    observer.observe(link);
  }
}

/** The same for a link that an island writes. */
export function observe(link: DomElement): void {
  if (link.matches("[data-rt-link^=viewport]")) {
    observer.observe(link);
  }
}

/** Asks for the page of a link when the pointer or the keyboard is on it. */
export function watchPointer(): void {
  const over = (event: Event): void => {
    const link = linkOf(event);
    if (link?.matches("[data-rt-link^=hover]") === true) {
      ahead(link);
    }
  };
  document.addEventListener("pointerover", over);
  document.addEventListener("focusin", over);
}
