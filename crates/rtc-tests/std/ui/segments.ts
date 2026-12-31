// What goes to a browser that has a part of the page on the screen: the content of the last layout that stays, and the slots that
// change. The pages are called as the router calls them.
// @std: ui/page, web/context
// @filename: main.ts
import { Ctx } from "rt:http";
import { answer } from "./app.tsx";

/** What the browser has, and the page that it asks for. */
type Asked = [known: string, path: string];

const ASKED: Asked[] = [
  ["", "/red/one"],
  ["root", "/red/one"],
  ["root,team/red", "/red/one?x=1&y=%20"],
  ["root,team/red", "/blue/one"],
  ["other,team/red", "/red/one"],
  ["root,team/red,root@side:menu/red/one", "/red/one"],
  ["root,team/red,root@side:menu/red/one", "/red/two"],
  ["root,team/red,root@side:menu/red/one", "/red/one?x=1"],
  ["root,team/red,root@side:menu/red/fails", "/red/fails"],
  ["root,root@side:menu/red/missing", "/red/missing"],
  ["root", "/red/breaks"],
  ["root", "/red/slow"],
  ["root,team/red,root@side:menu/red/slow", "/red/slow"],
  ["root,team/red,root@side:menu/red/holes", "/red/holes"],
  ["root,team/red,root@side:menu/red/late", "/red/late"],
  ["root,team/a%2Fb%2C--%3E", "/a%2Fb%2C--%3E/one"],
  // What intercepts a page: in a slot, in the place of the content, and when the browser has something else.
  ["root,root@side:menu/red/one", "/red/over"],
  ["root,team/red,root@side:menu/red/one", "/red/over"],
  ["root,!", "/red/over"],
  ["other", "/red/over"],
  ["", "/red/over"],
  ["root", "/red/overfails"],
  ["root,team/red", "/red/instead"],
  ["root,team/blue", "/red/instead"],
];

async function shown([known, path]: Asked): Promise<string> {
  const sign = path.includes("?") ? "&" : "?";
  const asked = known === "" ? path : `${path}${sign}_rt_segments=${encodeURIComponent(known)}`;
  const request = new Request(`https://a.example${asked}`);
  const ctx = Ctx.of(request, {});
  const response = await answer(ctx);
  const headers = ctx.answered(response);
  const parts = ["rt-segment", "cache-control"].map((name) => headers.get(name) ?? "-");
  const more = ["rt-over", "rt-transition"].filter((name) => headers.has(name));
  const what = [response.status, ...parts, ...more.map((name) => `${name}=${headers.get(name)}`)].join(" ");
  return `${path} with [${known}]: ${what}\n${await response.text()}`;
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const asked of ASKED) {
    lines.push(await shown(asked));
  }
  const wrong = new Request("https://a.example/red/one?_rt_segments=%");
  lines.push(`${(await answer(Ctx.of(wrong, {}))).headers.get("rt-segment")}`);
  return lines.join("\n");
}
// @filename: app.tsx
import type { Ctx, Metadata } from "rt:http";
import { type ErrorPageProps, type JSX, notFound, Suspense, Title } from "rt:ui";
import {
  among,
  Arriving,
  begun,
  beside,
  drawn,
  Failing,
  instead,
  Layered,
  Loading,
  moving,
  over,
  Shown,
} from "rt:ui/page";

interface Inside {
  children: JSX.Element;
  ctx: Ctx;
}

async function after(time: number): Promise<void> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, time);
  });
}

async function Slow({ name, time }: { name: string; time: number }): Promise<JSX.Element> {
  await after(time);
  return <b>{name}</b>;
}

/** The address in its menu is the one that the program sees. */
function Root({ children, side, ctx }: Inside & { side: JSX.Element }): JSX.Element {
  return (
    <html>
      <body>
        <nav>{ctx.url.pathname}{ctx.url.search}</nav>
        <aside>{side}</aside>
        {children}
      </body>
    </html>
  );
}

/** A layout with something that waits, which nobody sends when the layout stays. */
function Team({ children, ctx }: Inside): JSX.Element {
  return (
    <section>
      {ctx.url.pathname.endsWith("holes") ? <Suspense fallback="..."><Slow name="team" time={1} /></Suspense> : null}
      {children}
    </section>
  );
}

function Wrong({ error, status }: ErrorPageProps): JSX.Element {
  return <h1>wrong {status} {error.message}</h1>;
}

function Missing({ status }: ErrorPageProps): JSX.Element {
  return <h1>missing {status}</h1>;
}

function Whole({ error }: ErrorPageProps): JSX.Element {
  return <html><body>global {error.message}</body></html>;
}

function Menu({ ctx }: { ctx: Ctx }): JSX.Element {
  if (ctx.url.pathname.endsWith("breaks")) {
    throw new Error("no menu");
  }
  return <i>menu of {ctx.url.pathname}{ctx.url.search}</i>;
}

function Page({ ctx }: { ctx: Ctx }): JSX.Element {
  switch (ctx.url.pathname.split("/").at(-1)) {
    case "missing":
      return notFound();
    case "fails":
      throw new Error("no page");
    case "holes":
      return (
        <p>
          <Title>Holes</Title>
          <Suspense fallback="one"><Slow name="first" time={9} /></Suspense>
          <Suspense fallback="two"><Slow name="second" time={3} /></Suspense>
        </p>
      );
    default:
      return <p>page {ctx.url.pathname}</p>;
  }
}

function Data({ data }: { data: string }): JSX.Element {
  return <p>{data}</p>;
}

async function load(): Promise<string> {
  await after(3);
  return "loaded";
}

async function lateHead(): Promise<Metadata> {
  await after(3);
  return { description: "late" };
}

function Over({ ctx }: { ctx: Ctx }): JSX.Element {
  if (ctx.url.pathname.endsWith("fails")) {
    throw new Error("no photo");
  }
  return <dialog><Title>Over</Title>over {ctx.url.pathname}</dialog>;
}

/** What the router writes for a page that intercepts in the slot of the first layout. */
async function inSlot(ctx: Ctx, values: readonly string[]): Promise<Response> {
  return await drawn(ctx, (answer) =>
    moving(answer, true, beside(answer, [["root", 0]], "side", values,
      <Failing component={Whole} answer={answer} within={0}>
        <Layered
          answer={answer}
          at={0}
          slots={[{ name: "side", page: "over", content: <Shown component={Over} props={{ ctx }} /> }]}
          layout={(children, slots) => <Shown component={Root} props={{ ctx, side: slots[0], children }} />}
        >
          <></>
        </Layered>
      </Failing>)), []);
}

/** What the router writes for `[team]/[page].tsx` with a `_layout.tsx` in each folder, a slot in the first one and error pages. */
export async function answer(ctx: Ctx): Promise<Response> {
  const values = ctx.url.pathname.slice(1).split("/").map(decodeURIComponent);
  const name = values.at(-1) ?? "";
  if (name.startsWith("over") && over(ctx, [["root", 0]], values)) {
    return await inSlot(ctx, values);
  }
  const isInstead = name === "instead" && over(ctx, [["root", 0], ["team", 1]], values);
  const body = (page: JSX.Element, answer: Parameters<typeof Failing>[0]["answer"]): JSX.Element =>
    among(
      answer,
      [["root", 0], ["team", 1]],
      2,
      values,
      <Failing component={Whole} answer={answer} within={0}>
        <Layered
          answer={answer}
          at={0}
          slots={[{ name: "side", page: "menu", content: <Shown component={Menu} props={{ ctx }} /> }]}
          layout={(children, slots) => <Shown component={Root} props={{ ctx, side: slots[0], children }} />}
        >
          <Failing component={Wrong} answer={answer} within={1}>
            <Loading answer={answer} within={1} fallback="wait">
              <Layered
                answer={answer}
                at={1}
                layout={(children) => <Shown component={Team} props={{ ctx, children }} />}
              >
                <Failing component={Missing} answer={answer} within={2} status={404}>{page}</Failing>
              </Layered>
            </Loading>
          </Failing>
        </Layered>
      </Failing>,
    );
  if (name === "slow") {
    return await begun(ctx, load, (given, answer) =>
      body(<Arriving from={given}>{(data) => <Shown component={Data} props={{ data }} />}</Arriving>, answer), []);
  }
  return await drawn(
    ctx,
    (answer) => {
      const page = body(<Shown component={Page} props={{ ctx }} />, answer);
      return isInstead ? instead(answer, page) : page;
    },
    name === "late" ? [() => ({ title: "Late" }), lateHead] : [],
  );
}
