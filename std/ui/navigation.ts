import { elementAt } from "../lang/native.ts";
// What a component knows of the page that it is in, and what takes an island to another one, on the server:
// `std/ui/client/router.ts` has the ones of the browser.
import type { Ctx } from "../web/context.ts";
import { namesOf, parametersOf } from "../web/router.ts";
import { requestOfComponent } from "./component.ts";
import { escapedValue } from "./escape.ts";
import type { TypedHref } from "./href.ts";
import type { Output } from "./html.ts";

/** The code of a component that asks for the request when no route renders it. */
const NO_CONTEXT = "ERR_UI_CONTEXT";
/** The name of the `meta` with the parameters of the path. */
const PARAMS = "rt-params";

/** How `navigate` of a `Router` changes the page. */
export interface NavigateOptions {
  /** Whether the page takes the place of this one in the history. */
  replace?: boolean;
  /** Whether the page is seen from its beginning, which is so by default. */
  scroll?: boolean;
}

/** What an island goes to other pages with. */
export interface Router {
  navigate(href: TypedHref, options?: NavigateOptions): Promise<void>;
  back(): void;
  forward(): void;
  /** Asks the server for this page again. The islands keep their state. */
  refresh(): Promise<void>;
  prefetch(href: TypedHref): void;
}

/** The request of the page of the component that runs. */
export function request(): Ctx {
  const ctx = requestOfComponent();
  if (ctx === null) {
    const error = new Error(
      "Only the page of a route, or `render(page, { ctx })`, has an address that its components can ask for",
    );
    error.code = NO_CONTEXT;
    throw error;
  }
  return ctx;
}

function onlyInBrowser(): never {
  throw new Error(
    "An island goes to another page in the browser, and not while the server writes it",
  );
}

const router: Router = {
  navigate: async () => onlyInBrowser(),
  back: onlyInBrowser,
  forward: onlyInBrowser,
  refresh: async () => onlyInBrowser(),
  prefetch: onlyInBrowser,
};

/**
 * Takes an island to `url`, in this site or in another one. It runs in the browser: in a handler or in an effect. A
 * `Router` has the same for the routes of the program, whose addresses the compiler checks.
 * @example
 * ```ts
 * import { island } from "rt:ui";
 * function Next() {
 *   return <button onClick={() => navigate("/second")}>Next</button>;
 * }
 * export const LiveNext = island(Next);
 * ```
 */
export async function navigate(_url: string, _options?: { replace?: boolean }): Promise<void> {
  onlyInBrowser();
}

/**
 * What takes an island to another page. Its functions run in the browser: in a handler or in an effect.
 * @example
 * ```ts
 * import { island } from "rt:ui";
 * function Next() {
 *   const { navigate } = useRouter();
 *   return <button onClick={() => navigate("/second")}>Next</button>;
 * }
 * export const LiveNext = island(Next);
 * ```
 */
export function useRouter(): Router {
  return router;
}

/**
 * The path of the page, without the `base_path` of `rt.toml`.
 * @example
 * ```ts
 * function Here() {
 *   const path = usePathname();
 *   return <p>{path()}</p>;
 * }
 * ```
 */
export function usePathname(): () => string {
  const path = request().url.pathname;
  return () => path;
}

/** The names of the parameters of `pattern`: that of a catch-all keeps its `*`. */
function parametersIn(pattern: string): string[] {
  return pattern
    .split("/")
    .filter((part) => part.startsWith(":") || part.startsWith("*"))
    .map((part) => part.startsWith(":") ? part.slice(1) : part);
}

/** The parameters of the path of `ctx`, each one with its texts. */
function textsOf(ctx: Ctx): [name: string, text: string][] {
  if (ctx.pattern$ !== "") {
    const values = ctx.texts$;
    return namesOf(parametersIn(ctx.pattern$), values).map((name, place) => [
      name,
      elementAt(values, place),
    ]);
  }
  const texts: [string, string][] = [];
  for (const [name, value] of Object.entries(ctx.params)) {
    const all: unknown[] = Array.isArray(value) ? value : [value];
    texts.push(...all.map((one): [string, string] => [name, String(one)]));
  }
  return texts;
}

/**
 * The parameters of the path as a `P`. A path whose parameters are not a `P` does not exist, so the client reads a 404.
 * @example
 * ```ts
 * function Team() {
 *   const params = useParams<{ team: string }>();
 *   return <p>{params().team}</p>;
 * }
 * ```
 */
export function useParams<P extends object>(): () => P {
  const texts = textsOf(request());
  const made = parametersOf<P>(texts.map(([name]) => name), texts.map(([, text]) => text));
  return () => made;
}

/**
 * The query as a `Q`. One that is not a `Q`, the client reads why with a 400.
 * @example
 * ```ts
 * function Results() {
 *   const search = useSearchParams<{ page?: i64 }>();
 *   return <p>{search().page ?? 1}</p>;
 * }
 * ```
 */
export function useSearchParams<Q>(): () => Q {
  const query = request().query<Q>();
  return () => query;
}

/** Tells the islands of `to` the parameters of the path of the page, which the browser does not know. */
export function tellParams(to: Output): void {
  const { page } = to;
  const texts = page.ctx === null ? [] : textsOf(page.ctx);
  if (texts.length > 0) {
    const content = escapedValue(new URLSearchParams(texts).toString());
    page.write(PARAMS, `<meta name="${PARAMS}" content="${content}">`, to);
  }
}
