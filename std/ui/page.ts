// The pages of `src/routes/` (042 FR-006): what the module of the application, which the compiler writes, calls for each
// `.tsx` route, with the layouts and the error pages around it.
// @internal

import { detached } from "../core/native.ts";
import { forgetFlash } from "../http/fn/flash_cookie.ts";
import type { Ctx } from "../web/context.ts";
import { HttpError } from "../web/http_error.ts";
import type { Metadata, ResolvedMetadata } from "../web/metadata.ts";
import { ofRoute } from "../web/router.ts";
import { writeComponent } from "./component.ts";
import { ErrorBoundary, Suspense } from "./control.ts";
import { Meta } from "./head.ts";
import { type Child, type Element, errorOf, Html } from "./html.ts";
import { headOf, type Step } from "./page_head.ts";
import { type Late, NO_STYLES, opened, type Styles } from "./render.ts";

const OK: i32 = 200;
const SERVER_ERROR: i32 = 500;
const TYPE = "content-type";
const HTML_TYPE = "text/html; charset=utf-8";

/**
 * The default export of a `_layout.tsx`.
 * @example
 * ```ts
 * const layout: Layout = (props) => (
 *   <html>
 *     <body>{props.children}</body>
 *   </html>
 * );
 * export default layout;
 * ```
 */
export type Layout = (props: { children: Element; ctx: Ctx }) => Child;

/** The default export of a `.tsx` route, where `D` is what its `loader` gives. */
export type Page<D> = (props: { data: D; ctx: Ctx }) => Child;

/**
 * The `loader` of a `.tsx` route.
 * @example
 * ```ts
 * export const loader: Loader<{ id: string }, { name: string }> = (ctx) => ({
 *   name: `User ${ctx.params.id}`,
 * });
 * ```
 */
export type Loader<P extends object, D> = (ctx: Ctx<P>) => D | Promise<D>;

/**
 * What an error page gets.
 * @example
 * ```ts
 * export default function ErrorPage(props: ErrorPageProps) {
 *   return <h1>{props.status === 404 ? "No such page" : "Something went wrong"}</h1>;
 * }
 * ```
 */
export interface ErrorPageProps {
  readonly error: Error;
  /** The status of the answer, unless the page has already begun to go: 500 when `error` is no `HttpError`. */
  readonly status: i32;
  readonly ctx: Ctx;
}

/** What is known of the answer while the page is rendered. */
export class Answer {
  readonly ctx: Ctx;
  status: i32 = OK;
  headers = new Headers();
  /** Whether its status and its headers have gone. */
  hasBegun = false;

  constructor(ctx: Ctx) {
    this.ctx = ctx;
  }

  /** An error page takes the place of what threw `error`. Gives the status of the error. */
  failed(error: Error): i32 {
    const status = error instanceof HttpError ? error.status : SERVER_ERROR;
    this.status = status;
    this.headers = error instanceof HttpError ? new Headers(error.headers) : new Headers();
    if (status >= SERVER_ERROR) {
      this.ctx.failed$(error);
    }
    return status;
  }
}

/** Renders `component`, which may declare fewer props than `props` has. */
export function Shown<P extends object, E extends Child>({ component, props }: {
  component: (props: P) => E;
  props: P;
}): E {
  return component(props);
}

/** Renders what `children` gives for what the loader gave, or throws what the loader threw. */
export function Loaded<D>(props: { from: () => D; children: (data: D) => Element }): Element {
  return props.children(props.from());
}

/** The same for a page that shows something while its loader works. */
export async function Arriving<D>(
  props: { from: Promise<D | Response>; children: (data: D) => Element },
): Promise<Element> {
  const given = await props.from;
  if (given instanceof Response) {
    throw new TypeError(
      "The loader of a slot or of a page with a `_loading.tsx` gave a `Response`, and the answer is of the page",
    );
  }
  return props.children(given);
}

/** The page of a slot of a layout, whose loader starts when the layout shows it. */
export function Slotted<D>(
  props: { from: () => Promise<D | Response>; children: (data: D) => Element },
): Promise<Element> {
  return Arriving({ from: props.from(), children: props.children });
}

/** Throws the error whose page is to be rendered. */
export function Thrown({ error }: { error: Error }): Element {
  throw error;
}

export interface FailingProps {
  component: (props: ErrorPageProps) => Element;
  answer: Answer;
  /** The status of the errors that it is for; without it, all. */
  status?: number;
  /** The status of the errors that have a page of their own around this one. */
  except?: readonly number[];
  children: Element;
}

/** Renders `component`, an error page, when something of `children` throws. */
export function Failing({
  component,
  answer,
  status: own,
  except = [],
  children,
}: FailingProps): Element {
  const fallback = (error: Error): Element => {
    const known = error instanceof HttpError ? error.status : undefined;
    if ((own !== undefined && own !== known) || (known !== undefined && except.includes(known))) {
      throw error;
    }
    const { ctx } = answer;
    const status = answer.failed(error);
    return new Html((to) => {
      if (answer.hasBegun) {
        // The status said that the page was right.
        to.element(Meta({ name: "robots", content: "noindex" }));
      }
      writeComponent(to, () => component({ error, status, ctx }));
    });
  };
  return ErrorBoundary({ fallback, children });
}

/** The context for `_page`, with the parameters that its `ctx` declares. */
export function seen<P extends object, S extends object, D>(
  ctx: Ctx<object, S>,
  _page: (props: { ctx: Ctx<P, S>; data: D }) => Child,
  names: readonly string[],
  values: readonly string[],
): Ctx<P, S> {
  return ofRoute<P, S>(ctx, names, values);
}

/** What `loader` gives with the parameters that it declares. */
export async function loaded<P extends object, S extends object, D>(
  ctx: Ctx<object, S>,
  loader: (ctx: Ctx<P, S>) => D | Promise<D>,
  names: readonly string[],
  values: readonly string[],
): Promise<D> {
  return await loader(ofRoute<P, S>(ctx, names, values));
}

/** What `generate`, a `generateMetadata`, gives with the parameters that it declares. */
export async function generated<P extends object, S extends object>(
  ctx: Ctx<object, S>,
  generate: (ctx: Ctx<P, S>, parent: Promise<ResolvedMetadata>) => Metadata | Promise<Metadata>,
  names: readonly string[],
  values: readonly string[],
  parent: ResolvedMetadata | Promise<ResolvedMetadata>,
): Promise<Metadata> {
  return await generate(ofRoute<P, S>(ctx, names, values), Promise.resolve(parent));
}

/** The same for the page of an error, whose address may have no parameters. Without those that it needs, it says nothing. */
export async function generatedWithout<P extends object, S extends object>(
  ctx: Ctx<object, S>,
  generate: (ctx: Ctx<P, S>, parent: Promise<ResolvedMetadata>) => Metadata | Promise<Metadata>,
  parent: ResolvedMetadata | Promise<ResolvedMetadata>,
): Promise<Metadata> {
  let own: Ctx<P, S>;
  try {
    own = ofRoute<P, S>(ctx, [], []);
  } catch {
    return {};
  }
  return await generate(own, Promise.resolve(parent));
}

/** What goes first, and then the rest. */
async function* whole(first: string, rest: AsyncIterable<string>): AsyncGenerator<
  string,
  void,
  void
> {
  yield first;
  yield* rest;
}

async function answered(
  ctx: Ctx,
  body: (answer: Answer) => Element,
  { head, styles }: { head: string | Late; styles: Styles },
): Promise<Response> {
  const answer = new Answer(ctx);
  const { shell, rest } = await opened(body(answer), { head, styles, ctx });
  const { status, headers } = answer;
  answer.hasBegun = true;
  headers.set(TYPE, HTML_TYPE);
  if (rest !== null) {
    forgetFlash(ctx);
  }
  return rest === null
    ? new Response(shell, { status, headers })
    : ctx.stream(whole(shell, rest), { status, headers });
}

/** The answer with the page that `body` renders, whose head ends with what `steps` and `styles` give. */
export async function drawn(
  ctx: Ctx,
  body: (answer: Answer) => Element,
  steps: readonly Step[],
  styles: Styles = NO_STYLES,
): Promise<Response> {
  ctx.kind$ = "page";
  ctx.served$.hint(styles.hints);
  const response = await answered(ctx, body, { head: headOf(ctx, steps), styles });
  // An error that comes now is of the middleware around it.
  ctx.kind$ = "middleware";
  return response;
}

/** The same for a page with a loader, which runs at the same time as `steps`. It may give the answer itself. */
export async function paged<D>(
  ctx: Ctx,
  load: () => Promise<D | Response>,
  body: (from: () => D, answer: Answer) => Element,
  steps: readonly Step[],
  styles: Styles = NO_STYLES,
): Promise<Response> {
  ctx.kind$ = "page";
  ctx.served$.hint(styles.hints);
  const head = headOf(ctx, steps);
  let from: () => D;
  try {
    const given = await load();
    if (given instanceof Response) {
      ctx.kind$ = "middleware";
      return given;
    }
    from = (): D => given;
  } catch (thrown) {
    const error = errorOf(thrown);
    from = (): D => {
      throw error;
    };
  }
  const response = await answered(ctx, (answer) => body(from, answer), { head, styles });
  ctx.kind$ = "middleware";
  return response;
}

async function settled(task: Promise<unknown>): Promise<void> {
  await Promise.allSettled([task]);
}

/** The same for a page that shows something while it waits: the answer begins before the loader ends. */
export async function begun<D>(
  ctx: Ctx,
  load: () => Promise<D | Response>,
  body: (from: Promise<D | Response>, answer: Answer) => Element,
  steps: readonly Step[],
  styles: Styles = NO_STYLES,
): Promise<Response> {
  ctx.kind$ = "page";
  ctx.served$.hint(styles.hints);
  const head = headOf(ctx, steps);
  const from = load();
  // A layout that throws leaves nobody to wait for it.
  detached(settled(from));
  const response = await answered(ctx, (answer) => body(from, answer), { head, styles });
  ctx.kind$ = "middleware";
  return response;
}

export { Suspense };
export { pictured } from "./page_head.ts";
