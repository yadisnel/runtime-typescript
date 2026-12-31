// `magicLink` sends the link with a template, and its page knows who opened it.
// @filename: main.ts
import { type CookieJar, magicLink, type RecordServer, type RecordStore, type SessionContext } from "rt:auth";
import { mail } from "rt:mail";
import type { Duration } from "rt:time";

import { SignIn } from "./sign-in.tsx";

const lines: string[] = [];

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

/** A server of records that two replicas share. */
class Shared implements RecordServer, RecordStore {
  readonly uses: string[] = [];
  readonly #records = new Map<string, string>();

  records$(use: string): RecordStore {
    this.uses.push(use);
    return this;
  }

  async load(name: string): Promise<string | null> {
    return this.#records.get(name) ?? null;
  }

  async save(name: string, record: string, _ttl: Duration): Promise<void> {
    this.#records.set(name, record);
  }

  async renew(name: string, record: string, ttl: Duration): Promise<boolean> {
    const isThere = this.#records.has(name);
    if (isThere) {
      await this.save(name, record, ttl);
    }
    return isThere;
  }

  async remove(name: string): Promise<void> {
    this.#records.delete(name);
  }

  async take(name: string): Promise<string | null> {
    const record = this.#records.get(name) ?? null;
    this.#records.delete(name);
    return record;
  }
}

const COOKIE = "__Host-magic-link";
const mailer = mail.test();
const MESSAGE = {
  mailer,
  from: "shop@example.com",
  subject: "Your link",
  template: SignIn,
  url: "https://example.com/enter?lang=en",
};

/** The token in the text of the last message. */
function lastToken(): string {
  const text = mailer.sent.at(-1)?.text ?? "";
  return /[?&]token=([\w-]+)/.exec(text)?.[1] ?? "";
}

async function show(name: string, browser: Browser, store?: RecordServer): Promise<void> {
  const opened = await magicLink.verify(browser, lastToken(), store === undefined ? {} : { store });
  lines.push(`${name}: ${opened === null ? "null" : `${opened.email} ${opened.redirectTo ?? "-"}`}`);
}

async function refused(name: string, sending: Promise<void>): Promise<void> {
  const shown = await sending.then(() => "sent", (error: unknown) => error instanceof Error ? error.name : "?");
  lines.push(`${name}: ${shown}`);
}

export async function run(): Promise<string> {
  const browser = new Browser();
  await magicLink.send(browser, "ana@example.com", MESSAGE);
  const [message] = mailer.sent;
  const token = lastToken();
  lines.push(`${message?.from} ${JSON.stringify(message?.to)} ${message?.subject}`);
  lines.push(message?.text?.replace(token, "…") ?? "no text");
  lines.push(`the HTML has the link: ${message?.html?.includes(`https://example.com/enter?lang=en&amp;token=${token}`)}`);
  await show("another browser", new Browser());
  await show("the browser", browser);
  await show("again", browser);

  await magicLink.send(browser, "ana@example.com", { ...MESSAGE, redirectTo: "/orders" });
  await show("with a path", browser);

  const store = new Shared();
  await magicLink.send(browser, "luis@example.com", { ...MESSAGE, store });
  lines.push(`uses: ${store.uses.join(" ")}`);
  await show("a shared store", browser, store);

  const sent = mailer.sent.length;
  const cookie = browser.cookies.get(COOKIE);
  for (const redirectTo of ["https://evil.example/", "/.//evil.example/"]) {
    await refused(redirectTo, magicLink.send(browser, "ana@example.com", { ...MESSAGE, redirectTo }));
  }
  for (const email of ["ana@example.com, eve@evil.example", "Ana <ana@example.com>", "ana@example.com\r\nBcc: eve@evil.example"]) {
    await refused(JSON.stringify(email), magicLink.send(browser, email, MESSAGE));
  }
  lines.push(`emails of the wrong ones: ${mailer.sent.length - sent}`);
  lines.push(`the cookie is the same: ${browser.cookies.get(COOKIE) === cookie}`);
  return lines.join("\n");
}
// @filename: sign-in.tsx
import { mail } from "rt:mail";
import type { JSX } from "rt:ui";

export function SignIn({ url }: { url: string }): JSX.Element {
  return (
    <mail.Email>
      <mail.Text>Open it in the same browser.</mail.Text>
      <mail.Button href={url}>Sign in</mail.Button>
    </mail.Email>
  );
}
