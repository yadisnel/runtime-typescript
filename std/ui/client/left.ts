// What the action of a form left for this page when the browser sent the form itself, without the code of its island.
import { document, type DomElement } from "./dom.ts";
import { host } from "./elements.ts";
import { READY, TAG } from "./hydrate.ts";

/** The result of a form action, as the server writes it. */
export interface Left {
  /** The `id` of the form that was sent. */
  readonly form: string | null;
  readonly text: string;
}

/** What the action at `url` left, for a component of the page as the server wrote it: a later one starts anew. */
export function leftBy(url: string): Left | null {
  const island = (host() as DomElement | null)?.closest(TAG) ?? null;
  const written = document.querySelector("meta[name=rt-left]")?.getAttribute("content") ?? "";
  if (island === null || island.hasAttribute(READY) || written === "") {
    return null;
  }
  const [name, form, text] = JSON.parse(written) as [string, string | null, string];
  return url.endsWith(`/${name}`) ? { form, text } : null;
}
