// @std: auth/magic_link
// @std: auth/session
// The magic links (047 T011): one works once, in the browser that asked for it, and what looks at it does not use it up.
import type { Duration } from "rt:time";

import { type LinkStore, MagicLinks } from "rt:auth/magic_link";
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

export async function run(): Promise<string> {
  const store = new Memory();
  const links = new MagicLinks(store, ["a secret"]);
  const browser = new Browser();
  const token = await links.begin(browser, "ana@example.com");
  show("minutes", store.minutes);
  show("the store has the token", [...store.records].join(" ").includes(token));
  show("the cookie has the token", [...browser.cookies.values.values()].join(" ").includes(token));
  show("another browser", await links.verify(new Browser(), token));
  show("another token", await links.verify(browser, "another"));
  show("the browser", await links.verify(browser, token));
  show("again", await links.verify(browser, token));
  const first = await links.begin(browser, "ana@example.com");
  const cookie = browser.cookies.get("__Host-magic-link") ?? "";
  const second = await links.begin(browser, "ana@example.com");
  show("the one before", await links.verify(browser, first));
  show("the last", await links.verify(browser, second));
  browser.cookies.set("__Host-magic-link", cookie);
  const both = await Promise.all([links.verify(browser, first), links.verify(browser, first)]);
  show("two at once", both.filter((email) => email !== null).length);
  const old = await links.begin(browser, "ana@example.com");
  store.age();
  show("old", await links.verify(browser, old));
  return lines.join("\n");
}
