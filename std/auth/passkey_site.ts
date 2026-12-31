// Where the passkeys of a program are good, which its settings say: whoever sends a request writes its host.

import { PasskeyError } from "./passkey_ceremony.ts";

/** What the browser says of the page, and what the authenticator keeps a passkey for. */
export interface Site {
  readonly origin: string;
  readonly rpId: string;
  readonly name: string;
}

/** What a program says of its site. */
interface SiteSettings {
  readonly origin: string;
  readonly rpId?: string;
  readonly name?: string;
}

const LOCAL = "localhost";
/** The host of an address with a number in it, as `URL` writes them all. */
const NUMBERS = /^(\[|[0-9.]+$)/;

function wrong(what: string): PasskeyError {
  return new PasskeyError(what, "ERR_PASSKEY_ORIGIN");
}

function addressOf(origin: string): URL {
  if (origin === "") {
    const example = "such as https://shop.example";
    throw wrong(`\`origin\` is empty: it is where browsers find the program, ${example}`);
  }
  const said = `\`origin\` is ${JSON.stringify(origin)}`;
  const url = URL.parse(origin);
  if (url === null) {
    throw wrong(`${said}, which is not an address such as https://shop.example`);
  }
  const { protocol, hostname, pathname, search, hash, username, password } = url;
  const isLocal = hostname === LOCAL || hostname.endsWith(`.${LOCAL}`);
  if (protocol !== "https:" && !(protocol === "http:" && isLocal)) {
    throw wrong(`${said}, and passkeys need HTTPS outside of localhost`);
  }
  if (NUMBERS.test(hostname)) {
    throw wrong(`${said}, and an IP address has no passkeys`);
  }
  if (pathname !== "/" || `${search}${hash}${username}${password}` !== "") {
    throw wrong(`${said}, which has more than a scheme, a host and a port`);
  }
  return url;
}

/** Whether a page of `hostname` may use the passkeys of `rpId`. A name without a dot is of nobody, as `org`. */
function isIn(hostname: string, rpId: string): boolean {
  return hostname === rpId || rpId.includes(".") && hostname.endsWith(`.${rpId}`);
}

/** The site of some settings, which are checked before the program answers anybody. */
export function siteOf(settings: SiteSettings): Site {
  const { origin, hostname } = addressOf(settings.origin);
  const rpId = settings.rpId ?? hostname;
  if (!isIn(hostname, rpId)) {
    throw wrong(`\`rpId\` is ${JSON.stringify(rpId)}, and ${hostname} is not in that domain`);
  }
  return { origin, rpId, name: settings.name ?? rpId };
}
