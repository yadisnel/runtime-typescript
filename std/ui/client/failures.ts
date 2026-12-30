// The errors of an island go to the page as those that nothing catches, with the island that each one is of.
import { type DomElement, reportError } from "./dom.ts";

/** Where the error that the page hears of now is from. */
let place: DomElement | null = null;

/** Tells the page of `error`, which is of the island around `inside`. */
export function fail(inside: DomElement, error: Error): void {
  place = inside;
  // The listeners of the page run before it ends.
  reportError(error);
  place = null;
}

/** The island that failed: the name that the program gave it, or the one of its component. */
export function failing(): string {
  const island = place?.closest("rt-island");
  const [, component = ""] = (island?.getAttribute("data-i") ?? "").split("#");
  return island?.getAttribute("data-n") ?? component;
}
