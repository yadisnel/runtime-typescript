// Somebody with a browser without JavaScript: it keeps the cookies, sends the forms as they are and follows the answers.
import type { TestServer } from "rt:test";

const FORM = "application/x-www-form-urlencoded";
/** What the server writes around the values of an island. */
const MARKS = /<!--[[\]]-->/g;
/** The hidden fields of a form, with their values. */
const HIDDEN = /<input[^>]*type="hidden"[^>]*>/g;

export interface Page {
  status: number;
  path: string;
  text: string;
}

function attribute(tag: string, name: string): string {
  return new RegExp(` ${name}="([^"]*)"`).exec(tag)?.[1] ?? "";
}

export class Visitor {
  readonly #server: TestServer;
  readonly #language: string;
  readonly #cookies = new Map<string, string>();

  constructor(server: TestServer, language: string = "en") {
    this.#server = server;
    this.#language = language;
  }

  /** Asks for `path`, or sends it the `form` of a page. */
  async #ask(path: string, form?: { page: string; body: string }): Promise<Page> {
    const headers = new Headers({
      "accept": "text/html",
      "accept-language": this.#language,
      "cookie": [...this.#cookies].map(([name, value]) => `${name}=${value}`).join("; "),
    });
    if (form !== undefined) {
      headers.set("content-type", FORM);
      headers.set("referer", `http://localhost${form.page}`);
      headers.set("origin", "http://localhost");
    }
    const response = await this.#server.fetch(path, {
      method: form === undefined ? "GET" : "POST",
      headers,
      body: form?.body ?? null,
      redirect: "manual",
    });
    for (const cookie of response.headers.getSetCookie()) {
      const [pair = ""] = cookie.split(";");
      const at = pair.indexOf("=");
      this.#cookies.set(pair.slice(0, at), pair.slice(at + 1));
    }
    const next = response.headers.get("location");
    if (next !== null) {
      const { pathname } = new URL(next, "http://localhost");
      return await this.#ask(pathname);
    }
    const text = (await response.text()).replace(MARKS, "");
    return { status: response.status, path, text };
  }

  async open(path: string): Promise<Page> {
    return await this.#ask(path);
  }

  /** Writes `fields` in the form at `at` of the content of `page`, and sends it. */
  async send(page: Page, at: i32, fields: [string, string][]): Promise<Page> {
    const [, content = ""] = page.text.split("<main>");
    const form = content.split("<form")[at + 1] ?? "";
    const body = new URLSearchParams();
    for (const [tag = ""] of form.matchAll(HIDDEN)) {
      body.append(attribute(tag, "name"), attribute(tag, "value"));
    }
    for (const [name, value] of fields) {
      body.append(name, value);
    }
    const action = attribute(form.slice(0, form.indexOf(">") + 1), "action");
    const sent = { page: page.path, body: body.toString() };
    return await this.#ask(action === "" ? page.path : action, sent);
  }
}
