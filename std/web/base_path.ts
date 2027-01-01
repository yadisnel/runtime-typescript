// The path that the application is under, which the browser sees and the program does not.
import { programSetting } from "./native.ts";
import { underBase } from "./under_base.ts";

/** `routing.base_path` of `rt.toml`, without a bar at its end. */
export const BASE: string = programSetting("routing.base_path").replace(/\/+$/, "");
/** What a text without a host of its own takes the host of. Nobody has this name (RFC 2606). */
const NO_HOST = "own.invalid";

/**
 * Where `url` leads the browser from the page `here`, whose path has no `base`. A text without a host is a path of the
 * program, so it goes under `base`, unless it is that of an `asset`; a `URL` and a text with its host are whole.
 */
export function leadsTo(url: string | URL, here: URL, base: string = BASE): URL {
  const to = new URL(url, here);
  if (
    base !== "" &&
    typeof url === "string" &&
    new URL(url, `https://${NO_HOST}`).hostname === NO_HOST
  ) {
    to.pathname = underBase(to.pathname, base);
  }
  return to;
}
