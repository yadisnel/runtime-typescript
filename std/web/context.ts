// `Ctx` (033): a request with what its route, its middleware and its answer add to it.
import { Cookies } from "./cookies.ts";

const TYPE = "content-type";
const TEXT_TYPE = "text/plain; charset=utf-8";
const JSON_TYPE = "application/json";
const HTML_TYPE = "text/html; charset=utf-8";
const FOUND = 302;
const NOT_FOUND = 404;
const REDIRECTS = [301, FOUND, 303, 307, 308];

/** `init` with the type `type`, unless it has another. */
function typed(init: ResponseInit, type: string): ResponseInit {
  const headers = new Headers(init.headers);
  if (!headers.has(TYPE)) {
    headers.set(TYPE, type);
  }
  return { ...init, headers };
}

export class Ctx<P extends object = object> {
  readonly req: Request;
  readonly params: P;
  /** The headers that go with the answer besides its own. */
  readonly #added = new Headers();
  #url: URL | undefined;
  #cookies: Cookies | undefined;

  private constructor(req: Request, params: P) {
    this.req = req;
    this.params = params;
  }

  static of<P extends object>(req: Request, params: P): Ctx<P> {
    return new Ctx(req, params);
  }

  get url(): URL {
    this.#url ??= new URL(this.req.url);
    return this.#url;
  }

  get method(): string {
    return this.req.method;
  }

  get headers(): Headers {
    return this.req.headers;
  }

  get cookies(): Cookies {
    this.#cookies ??= Cookies.of(this.req.headers, this.#added);
    return this.#cookies;
  }

  json<T>(value: T, init: ResponseInit = {}): Response {
    const text: string | undefined = JSON.stringify(value);
    if (text === undefined) {
      throw new TypeError("The value has no form in JSON");
    }
    return new Response(text, typed(init, JSON_TYPE));
  }

  text(body: string, init: ResponseInit = {}): Response {
    return new Response(body, typed(init, TEXT_TYPE));
  }

  /** `body` goes as it is: what comes from outside must be escaped before. */
  html(body: string, init: ResponseInit = {}): Response {
    return new Response(body, typed(init, HTML_TYPE));
  }

  /** `url` may be relative: the browser reads it from the URL of the request. */
  redirect(url: string | URL, status: 301 | 302 | 303 | 307 | 308 = FOUND): Response {
    if (!REDIRECTS.includes(status)) {
      throw new RangeError(`The status ${status} is not one of a redirect`);
    }
    // Written as a URL, a text of the program has no character that a header does not take.
    const { href } = new URL(url, this.url);
    return new Response(null, { status, headers: [["location", href]] });
  }

  notFound(): Response {
    return this.status(NOT_FOUND, "Not Found");
  }

  status(code: number, body?: string): Response {
    return body === undefined
      ? new Response(null, { status: code })
      : this.text(body, { status: code });
  }

  header(name: string, value: string): void {
    if (name.toLowerCase() === TYPE) {
      this.#added.set(name, value);
    } else {
      this.#added.append(name, value);
    }
  }

  /**
   * The headers of `response` with those of `header` and the cookies. `response` stays as it is: a program may
   * answer many requests with the same one.
   */
  answered(response: Response): Headers {
    const headers = new Headers(response.headers);
    for (const [name, value] of this.#added) {
      if (name === TYPE) {
        headers.set(name, value);
      } else {
        headers.append(name, value);
      }
    }
    return headers;
  }
}
