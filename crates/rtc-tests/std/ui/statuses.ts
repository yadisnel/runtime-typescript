// The pages of the errors 401, 403 and 404, `_global-error.tsx` and `_loading.tsx`, called as the router calls them (067 FR-006,
// FR-007).
// @std: ui/page, web/context, web/router
// @filename: main.ts
import { Ctx } from "rt:http";
import { type Place, routed } from "rt:web/router";
import { answer, REFUSALS } from "./app.tsx";

function place(route: number, fixed: string[], after: number[]): Place {
  return { route, fixed, after, parameter: -1, rest: -1, scope: -1 };
}

/** In the order that the places of a tree have. */
const NAMES = ["broken", "given", "handler", "loading", "lost", "page", "secret", "teapot", "twice"];

const APPLICATION = routed(
  {
    hosts: [],
    tree: [place(-1, NAMES, NAMES.map((_, at) => at + 1)), ...NAMES.map((_, at) => place(at, [], []))],
    routes: NAMES.map((name) => ({ pattern: `/${name}`, methods: ["GET"], scope: -1 })),
  },
  answer,
  (_ctx, _scope, inner) => inner(),
  REFUSALS,
);

async function shown(path: string, accept: string | null): Promise<string> {
  const headers: [string, string][] = accept === null ? [] : [["accept", accept]];
  const request = new Request(`https://a.example${path}`, { headers });
  const start = `${path} ${accept ?? "-"}: `;
  try {
    const response = await APPLICATION.fetch(request, Ctx.of(request, {}));
    return `${start}${response.status}\n${await response.text()}`;
  } catch (error) {
    return `${start}thrown ${error instanceof Error ? `${error.name} ${error.message}` : "?"}`;
  }
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const name of NAMES) {
    lines.push(await shown(`/${name}`, "text/html"));
  }
  for (const accept of [null, "*/*", "application/json"]) {
    lines.push(await shown("/nothing", accept), await shown("/handler", accept));
  }
  return lines.join("\n");
}
// @filename: app.tsx
import { type Ctx, HttpError, type Metadata } from "rt:http";
import { type ErrorPageProps, forbidden, type JSX, notFound, unauthorized } from "rt:ui";
import {
  Arriving,
  begun,
  drawn,
  Failing,
  generatedWithout,
  loaded,
  Shown,
  Suspense,
  Thrown,
} from "rt:ui/page";
import { guarded, type Refusals } from "rt:web/router";

function Layout(props: { children: JSX.Element; ctx: Ctx }): JSX.Element {
  return <html><body><nav>{props.ctx.url.pathname}</nav>{props.children}</body></html>;
}

function Missing({ status, error }: ErrorPageProps): JSX.Element {
  return <h1>missing {status} {error.message}</h1>;
}

function Forbidden({ status }: ErrorPageProps): JSX.Element {
  return <h1>forbidden {status}</h1>;
}

function Wrong({ status, error }: ErrorPageProps): JSX.Element {
  return <h1>wrong {status} {error.message}</h1>;
}

/** An error page that has no element of its own. */
function Twice(): JSX.Element {
  return notFound();
}

function Whole({ status, error }: ErrorPageProps): JSX.Element {
  return <html><body>global {status} {error.message}</body></html>;
}

function BrokenLayout(): JSX.Element {
  throw new Error("no layout");
}

function Page({ ctx }: { ctx: Ctx }): JSX.Element {
  switch (ctx.url.pathname) {
    case "/page":
      return notFound();
    case "/secret":
      return forbidden();
    case "/twice":
      throw new Error("inside");
    default:
      return unauthorized();
  }
}

function Data({ data }: { data: string }): JSX.Element {
  return <p>{data}</p>;
}

function Wait(): JSX.Element {
  return <i>wait</i>;
}

async function loader(ctx: Ctx): Promise<string | Response> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 5);
  });
  switch (ctx.url.pathname) {
    case "/lost":
      return notFound();
    case "/given":
      return ctx.redirect("/page");
    default:
      return "loaded";
  }
}

/** The error pages of a folder around `children`, as the router puts them. */
function around(ctx: Ctx, answer: Parameters<typeof Failing>[0]["answer"], children: JSX.Element): JSX.Element {
  const known = <Failing component={Forbidden} answer={answer} status={403}>{children}</Failing>;
  const missing = <Failing component={Missing} answer={answer} status={404}>{known}</Failing>;
  const all = <Failing component={Wrong} answer={answer}>{missing}</Failing>;
  return <Shown component={Layout} props={{ ctx, children: all }} />;
}

async function handler(ctx: Ctx): Promise<Response> {
  await Promise.resolve();
  throw new HttpError(ctx.url.pathname === "/teapot" ? 418 : 404, "from a handler");
}

function titled(ctx: Ctx<{ id?: i32 }>): Metadata {
  return { title: `Without ${ctx.params.id ?? "id"}` };
}

function numbered(ctx: Ctx<{ id: i32 }>): Metadata {
  return { title: `Number ${ctx.params.id}` };
}

export const REFUSALS: Refusals = {
  places: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  routes: [0, 0, 0, 0, 0, 0, 0, 0, 0],
  statuses: [[403, 404]],
  answer: (ctx, _covers, error) =>
    drawn(ctx, (answer) => around(ctx, answer, <Thrown error={error} />), [
      (parent) => generatedWithout(ctx, titled, parent),
      (parent) => generatedWithout(ctx, numbered, parent),
    ]),
};

export function answer(ctx: Ctx, _route: number, _method: string, values: readonly string[]): Promise<Response> {
  switch (ctx.url.pathname) {
    case "/handler":
    case "/teapot":
      return guarded(ctx, REFUSALS, 0, () => handler(ctx));
    case "/twice":
      return drawn(ctx, (answer) =>
        around(
          ctx,
          answer,
          <Failing component={Twice} answer={answer} except={[403, 404]}>
            <Shown component={Page} props={{ ctx }} />
          </Failing>,
        ), []);
    case "/loading":
    case "/lost":
    case "/given":
      return begun(ctx, () => loaded(ctx, loader, [], values), (from, answer) =>
        around(
          ctx,
          answer,
          <Suspense fallback={<Shown component={Wait} props={{}} />}>
            <Arriving from={from}>{(data) => <Shown component={Data} props={{ data }} />}</Arriving>
          </Suspense>,
        ), []);
    case "/broken":
      return drawn(ctx, (answer) => (
        <Failing component={Whole} answer={answer}><Shown component={BrokenLayout} props={{}} /></Failing>
      ), []);
    default:
      return drawn(ctx, (answer) => around(ctx, answer, <Shown component={Page} props={{ ctx }} />), []);
  }
}
