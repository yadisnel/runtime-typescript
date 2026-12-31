// The pages with holes: their shell, and what each request puts in it.
// @std: cache/tags, ui/shell, ui/still, web/drafts, web/still_calls
// @filename: main.ts
import { draftMode, revalidateTag, updateTag } from "rt:cache";
import { inAction } from "rt:cache/tags";
import { Ctx } from "rt:http";
import { json } from "rt:json";
import { shell, startShell } from "rt:ui/shell";
import { taken } from "rt:ui/still";
import { drafts } from "rt:web/drafts";
import { replacePage } from "rt:web/still_calls";
import { bare, islands, left, page, tagged } from "./page.tsx";

const SITE = "https://a.example";

type Draw = (ctx: Ctx, values: readonly string[]) => Promise<Response>;

interface Kept {
  readonly address: string;
  readonly headers: string[];
  readonly html: string;
}

function asked(name: string): Ctx {
  return Ctx.of(new Request(`${SITE}/`, { headers: { cookie: `name=${name}` } }), {});
}

/** What the build gets of the page, or its error. */
async function built(draw: Draw): Promise<string> {
  await startShell(SITE, "/", null, async () => [[]], draw);
  try {
    return taken();
  } catch (error) {
    return `${error}`;
  }
}

/** Serves the page of the build `made` in this core. */
async function served(made: string): Promise<void> {
  const [kept] = json.parse<Kept[]>(made);
  if (kept === undefined) {
    throw new Error("The build has made no page");
  }
  const { address, headers, html } = kept;
  await replacePage(asked("").served$, { address, headers, html }, "rt-build");
}

async function answered(name: string, draw: Draw, ctx = asked(name)): Promise<string> {
  const response = await shell(ctx, SITE, "/", [], null, draw);
  const headers = [...ctx.answered(response)].map(([key, value]) => `${key}: ${value}`).join("\n");
  return `${headers}\n${await response.text()}`;
}

/** What the browser of an editor in draft mode gets. */
async function drafted(draw: Draw): Promise<string> {
  const before = asked("ana");
  draftMode(before).enable();
  const [given = ""] = before.answered(new Response(null)).getSetCookie();
  const [cookie = ""] = given.split("; ");
  const ctx = asked(`ana; ${cookie}`);
  const end = drafts.begin?.(ctx);
  const text = await answered("ana", draw, ctx);
  end?.();
  return text;
}

async function turn(): Promise<void> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 0);
  });
}

export async function run(): Promise<string> {
  const lines = [await built(bare)];
  const made = await built(page);
  lines.push(made);
  await served(made);
  lines.push(await answered("ana", page), await answered("slow", page));

  // A page without holes is whole, and it is made again when a tag of its pieces changes.
  await served(await built(tagged));
  const changes = [
    async (): Promise<void> => {},
    (): Promise<void> => revalidateTag("books"),
    (): Promise<void> => inAction.run(true, () => updateTag("books")),
  ];
  for (const change of changes) {
    await change();
    for (let time = 0; time < 3; time += 1) {
      lines.push(await answered("ana", tagged));
      await turn();
    }
  }
  // An editor gets a page of the request, and nobody else sees it.
  lines.push(await drafted(tagged), await answered("ana", tagged));
  await served(made);
  lines.push(await drafted(page));

  // The scripts of the islands of the shell are in it, and those of a hole come with the hole.
  const ofIslands = await built(islands);
  await served(ofIslands);
  lines.push(ofIslands, await answered("ana", islands));

  // What a form left is of the request, so the first hole that knows it tells the code of the islands.
  const ofForm = await built(left);
  await served(ofForm);
  lines.push(await answered("ana", left));
  return lines.join("\n\n");
}
// @filename: page.tsx
import { cachedComponent, cacheTag, connection } from "rt:cache";
import type { Ctx } from "rt:http";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";
import { ErrorBoundary, Field, island, type JSX, Suspense } from "rt:ui";
import { drawn } from "rt:ui/page";

/** It waits for the request, and nothing is around it. */
export async function bare(ctx: Ctx): Promise<Response> {
  const Name = async (): Promise<JSX.Element> => <b>{ctx.cookies.get("name") ?? ""}</b>;
  return await drawn(ctx, () => <Name />, []);
}

const Books = cachedComponent(async (): Promise<JSX.Element> => {
  cacheTag("books");
  return <ul><li>Kindred</li></ul>;
});

/** The name of `slow` comes after everything that waits for nothing. */
export async function page(ctx: Ctx): Promise<Response> {
  const Name = async (): Promise<JSX.Element> => {
    const name = ctx.cookies.get("name") ?? "";
    if (name === "slow") {
      await sleep(Duration.millis(20));
    }
    return <b>{name}</b>;
  };
  const Cart = async (): Promise<JSX.Element> => {
    await connection();
    return (
      <section>
        <title>The cart</title>
        <Suspense fallback={<i>offers</i>}>
          <Name />
        </Suspense>
      </section>
    );
  };
  const Broken = async (): Promise<JSX.Element> => {
    await connection();
    throw new Error("no offers");
  };
  return await drawn(ctx, () => (
    <html lang="en">
      <body>
        <title>The shop</title>
        <Suspense fallback={<i>books</i>}>
          <Books />
          <Suspense fallback={<i>name</i>}>
            <Name />
          </Suspense>
        </Suspense>
        <Suspense fallback={<i>cart</i>}>
          <Cart />
        </Suspense>
        <Field name="search" label="Search" />
        <ErrorBoundary fallback={(error) => <em>{error.message}</em>}>
          <Suspense fallback={<i>broken</i>}>
            <Broken />
          </Suspense>
        </ErrorBoundary>
      </body>
    </html>
  ), []);
}

interface Named {
  name: string;
}

// The compiler gives `island` its last argument.
const Kept = island((props: Named) => <p>{props.name}</p>, {}, "/_a/rt.js#/_a/a.js#Kept");
const Asked = island((props: Named) => <b>{props.name}</b>, {}, "/_a/rt.js#/_a/b.js#Asked");

export async function islands(ctx: Ctx): Promise<Response> {
  const Name = async (): Promise<JSX.Element> => <Asked name={ctx.cookies.get("name") ?? ""} />;
  return await drawn(ctx, () => (
    <html lang="en">
      <body>
        <Kept name="all" />
        <Suspense fallback={<i>name</i>}>
          <Name />
        </Suspense>
      </body>
    </html>
  ), []);
}

/** A page whose island has the result of a form that the browser sent itself. */
export async function left(ctx: Ctx): Promise<Response> {
  const Told = async (): Promise<JSX.Element> => {
    const name = ctx.cookies.get("name") ?? "";
    ctx.left$ = `["join",null,"${name}"]`;
    return <Kept name={name} />;
  };
  return await drawn(ctx, () => (
    <html lang="en">
      <body>
        <Kept name="all" />
        <Suspense fallback={<i>form</i>}>
          <Told />
        </Suspense>
      </body>
    </html>
  ), []);
}

let version = 0;

const Versions = cachedComponent(async (): Promise<JSX.Element> => {
  cacheTag("books");
  version += 1;
  return <p>v{version}</p>;
});

export async function tagged(ctx: Ctx): Promise<Response> {
  return await drawn(ctx, () => <Versions />, []);
}
