// Somebody with a browser without JavaScript: it keeps the cookies, sends the forms as they are and follows the answers.
import { session, type Registry } from "./registry.ts";

const FORM = "application/x-www-form-urlencoded";
const ORIGIN = "https://registry.test";
const HIDDEN = /<input[^>]*type="hidden"[^>]*>/g;

export interface Page {
  readonly status: number;
  readonly path: string;
  readonly text: string;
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

  /** Signs in as an account, with or without its second factor. */
  async signIn(account: string, isProved = true): Promise<void> {
    const [, cookie] = await session(account, isProved);
    this.#keep(cookie);
  }

  #keep(pair: string): void {
    const at = pair.indexOf("=");
    this.#cookies.set(pair.slice(0, at), pair.slice(at + 1));
  }

  /** Asks for `path`, or sends it the form with `body` of the page at `from`. */
  async #ask(path: string, from = "", body: string | null = null): Promise<Page> {
    const headers = new Headers([
      ["accept", "text/html"],
      ["accept-language", this.#language],
      ["cookie", [...this.#cookies].map(([name, value]) => `${name}=${value}`).join("; ")],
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
    for (const cookie of answer.headers.getSetCookie()) {
      this.#keep(cookie.split(";")[0] ?? "");
    }
    const next = answer.headers.get("location");
    if (next !== null) {
      const { pathname, search } = new URL(next, ORIGIN);
      return await this.#ask(`${pathname}${search}`);
    }
    return { status: answer.status, path, text: await answer.text() };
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
