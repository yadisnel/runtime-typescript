// @std: auth/link_store
// @std: auth/magic_link
// @std: auth/process_links
// @std: auth/sealed
// @std: auth/session
// The magic links (047 T011): one works once, in the browser that asked for it, and what looks at it does not use it up.
import { Duration } from "rt:time";

import type { LinkStore } from "rt:auth/link_store";
import { MagicLinks } from "rt:auth/magic_link";
import { processLinks } from "rt:auth/process_links";
import { Sealer } from "rt:auth/sealed";
import type { CookieJar, SessionContext } from "rt:auth/session";

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

class Jar implements CookieJar {
  readonly values = new Map<string, string>();

  get(name: string): string | undefined {
    return this.values.get(name);
  }

  set(name: string, value: string): void {
    this.values.set(name, value);
  }

  delete(name: string): void {
    this.values.delete(name);
  }
}

class Browser implements SessionContext {
  readonly cookies = new Jar();
}

class Memory implements LinkStore {
  records = new Map<string, string>();
  minutes = 0;

  async save(name: string, record: string, ttl: Duration): Promise<void> {
    this.minutes = ttl.totalSeconds() / 60;
    this.records.set(name, record);
  }

  async take(name: string): Promise<string | null> {
    const record = this.records.get(name) ?? null;
    this.records.delete(name);
    return record;
  }

  /** Makes the links as if they had been asked for long ago. */
  age(): void {
    for (const [name, record] of [...this.records]) {
      this.records.set(name, record.replace(/"until":[0-9]+/, `"until":${Date.now()}`));
    }
  }
}

const PAGE = "https://example.com/enter?lang=en";

function tokenOf(link: string): string {
  return new URL(link).searchParams.get("token") ?? "";
}

async function emailOf(links: MagicLinks, browser: Browser, link: string): Promise<string> {
  const opened = await links.verify(browser, tokenOf(link));
  return opened === null ? "null" : opened.redirectTo === undefined ? opened.email : `${opened.email} to ${opened.redirectTo}`;
}

export async function run(): Promise<string> {
  lines.length = 0;
  const store = new Memory();
  const sealer = new Sealer(["a secret"], "magic link");
  const links = new MagicLinks(store, () => sealer);
  const browser = new Browser();
  const begin = async (redirectTo?: string): Promise<string> =>
    await links.begin(browser, "ana@example.com", redirectTo === undefined ? { url: PAGE } : { url: PAGE, redirectTo });
  const link = await begin();
  const token = tokenOf(link);
  show("link", link.replace(token, "…"));
  show("bytes of the token", Uint8Array.fromBase64(token, { alphabet: "base64url" }).length);
  show("minutes", store.minutes);
  show("the store has the token", [...store.records].join(" ").includes(token));
  show("the cookie has the token", [...browser.cookies.values.values()].join(" ").includes(token));
  show("another browser", await emailOf(links, new Browser(), link));
  show("another token", await links.verify(browser, "another"));
  show("the browser", await emailOf(links, browser, link));
  show("again", await emailOf(links, browser, link));
  const first = await begin();
  const cookie = browser.cookies.get("__Host-magic-link") ?? "";
  const second = await begin("/orders?page=2#last");
  show("the one before", await emailOf(links, browser, first));
  show("the last", await emailOf(links, browser, second));
  browser.cookies.set("__Host-magic-link", cookie);
  const both = await Promise.all([emailOf(links, browser, first), emailOf(links, browser, first)]);
  show("two at once", both.filter((email) => email !== "null").length);
  const old = await begin();
  store.age();
  show("old", await emailOf(links, browser, old));
  for (const path of ["https://evil.example/", "//evil.example/", "/\\evil.example", "/.//evil.example/", "/a/..//evil.example"]) {
    show(path, await begin(path).then(() => "sent", (error: unknown) => String(error)));
  }

  await processLinks.save("a", "one", Duration.minutes(1));
  await processLinks.save("b", "two", Duration.millis(-1));
  show("ended", await processLinks.take("b"));
  show("in the process", await processLinks.take("a"));
  show("taken", await processLinks.take("a"));
  return lines.join("\n");
}
