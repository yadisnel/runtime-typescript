// Somebody with a browser without JavaScript: it keeps the cookies, sends the forms as they are and follows the answers.
import { random } from "rt:crypto";

import { session, type Registry } from "./registry.ts";

const CSRF = "__Host-rt-csrf";
const FORM = "application/x-www-form-urlencoded";
const ORIGIN = "https://registry.test";
const HIDDEN = /<input[^>]*type="hidden"[^>]*>/g;

export interface Page {
  readonly status: number;
  readonly path: string;
  readonly text: string;
}

/** The path of an address of the registry, which an answer gives whole. */
function pathOf(address: string): string {
  const { origin, pathname, search } = new URL(address, ORIGIN);
  return origin === ORIGIN ? `${pathname}${search}` : address;
}

function attribute(tag: string, name: string): string {
  return new RegExp(` ${name}="([^"]*)"`).exec(tag)?.[1] ?? "";
}

export class Visitor {
  readonly #registry: Registry;
  readonly #language: string;
  readonly #cookies = new Map<string, string>();

  constructor(registry: Registry, language: string = "en") {
    this.#registry = registry;
    this.#language = language;
  }

  /** Another browser with the cookies that this one has now, as who takes them. */
  copy(): Visitor {
    const other = new Visitor(this.#registry, this.#language);
    for (const [name, value] of this.#cookies) {
      other.#cookies.set(name, value);
    }
    return other;
  }

  /** Signs in as an account, with or without its second factor. */
  async signIn(account: string, isProved = true): Promise<void> {
    const [, cookie] = await session(account, isProved);
    this.#keep(cookie);
  }

  #keep(pair: string): void {
    const at = pair.indexOf("=");
    this.#cookies.set(pair.slice(0, at), pair.slice(at + 1));
  }

  #keepAll(answer: Response): void {
    for (const cookie of answer.headers.getSetCookie()) {
      this.#keep(cookie.split(";")[0] ?? "");
    }
  }

  #cookie(): string {
    return [...this.#cookies].map(([name, value]) => `${name}=${value}`).join("; ");
  }

  /** Asks for `path`, or sends it the form with `body` of the page at `from`. */
  async #ask(path: string, from = "", body: string | null = null): Promise<Page> {
    const headers = new Headers([
      ["accept", "text/html"],
      ["accept-language", this.#language],
      ["cookie", this.#cookie()],
    ]);
    if (body !== null) {
      headers.set("content-type", FORM);
      headers.set("referer", `${ORIGIN}${from}`);
      headers.set("origin", ORIGIN);
    }
    const init: RequestInit = { headers, redirect: "manual" };
    const answer = body === null
      ? await this.#registry.ask("GET", path, init)
      : await this.#registry.ask("POST", path, { ...init, body });
    this.#keepAll(answer);
    const next = answer.headers.get("location");
    if (next !== null) {
      return await this.#ask(pathOf(next));
    }
    return { status: answer.status, path, text: await answer.text() };
  }

  /** Calls an action as an island does, in the page of `origin`. The page of the answer has the path that the action
   * goes to, or its own. */
  async call(
    path: string,
    input: object | null,
    origin: string = ORIGIN,
    more: [string, string][] = [],
  ): Promise<Page> {
    const token = this.#cookies.get(CSRF) ?? random.token();
    this.#cookies.set(CSRF, token);
    const headers: [string, string][] = [
      ["accept", "application/json"],
      ["accept-language", this.#language],
      ["content-type", "application/json"],
      ["cookie", this.#cookie()],
      ["origin", origin],
      ["x-rt-csrf", token],
      ...more,
    ];
    const body = JSON.stringify(input);
    const answer = await this.#registry.ask("POST", `${origin}${path}`, { headers, body });
    this.#keepAll(answer);
    const next = answer.headers.get("x-rt-redirect") ?? path;
    return { status: answer.status, path: pathOf(next), text: await answer.text() };
  }

  async open(path: string): Promise<Page> {
    return await this.#ask(path);
  }

  /** Writes `fields` in the form of `page` whose button says `button`, and sends it. */
  async send(page: Page, button: string, fields: [string, string][] = []): Promise<Page> {
    const form = page.text.split("<form").find((one) => one.includes(`>${button}</button>`));
    if (form === undefined) {
      throw new Error(`${page.path} has no form with the button ${button}`);
    }
    const body = new URLSearchParams();
    for (const [tag = ""] of form.matchAll(HIDDEN)) {
      body.append(attribute(tag, "name"), attribute(tag, "value"));
    }
    for (const [name, value] of fields) {
      body.append(name, value);
    }
    return await this.#ask(attribute(form, "action"), page.path, body.toString());
  }
}
