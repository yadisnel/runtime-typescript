// @std: ui/page, web/context, test/host
// What a page still waits for when the test server closes: a client that has left, one that never read the page, and a part
// that only ends when it knows that nobody waits.
// @filename: main.ts
import type { Ctx } from "rt:http";
import { testServer } from "rt:test";
import { host } from "rt:test/host";
import { page, take } from "./app.tsx";

async function told(what: string, use: (response: Response) => Promise<void>, path = "/"): Promise<string> {
  const server = await testServer();
  await use(await server.fetch(path));
  await server.close();
  return `${what}: ${take()}`;
}

async function cut(response: Response): Promise<void> {
  const reader = response.body?.getReader();
  const first = await reader?.read();
  await reader?.cancel();
  if (first?.done !== false) {
    throw new Error("the page has no start");
  }
}

export async function run(): Promise<string> {
  host(() => ({ fetch: (_: Request, ctx: Ctx) => page(ctx) }));
  const lines = [
    await told("read", async (response) => {
      await response.text();
    }),
    await told("cut", cut),
    await told("never read", async () => {}),
    await told("cut with a signal", cut, "/signal"),
    await told("never read with a signal", async () => {}, "/signal"),
  ];
  return lines.join("\n");
}
// @filename: app.tsx
import type { Ctx } from "rt:http";
import { type JSX, Suspense } from "rt:ui";
import { drawn, Shown } from "rt:ui/page";

const notes: string[] = [];

/** What the parts have said since the last call. */
export function take(): string {
  return notes.splice(0).join(", ");
}

async function Slow({ name, millis, children }: {
  name: string;
  millis: number;
  children?: JSX.Element;
}): Promise<JSX.Element> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, millis);
  });
  notes.push(name);
  return <b>{name}{children}</b>;
}

async function Watching({ ctx }: { ctx: Ctx }): Promise<JSX.Element> {
  const left = Promise.withResolvers<void>();
  ctx.signal.addEventListener("abort", () => left.resolve());
  await left.promise;
  notes.push(ctx.signal.reason?.name ?? "no reason");
  ctx.signal.throwIfAborted();
  return <b>never</b>;
}

function Inside(): JSX.Element {
  return <Suspense fallback="..."><Slow name="inner" millis={5} /></Suspense>;
}

function Home({ ctx }: { ctx: Ctx }): JSX.Element {
  if (ctx.url.pathname === "/signal") {
    return <main><Suspense fallback="..."><Watching ctx={ctx} /></Suspense></main>;
  }
  return (
    <main>
      <Suspense fallback="..."><Slow name="first" millis={5}><Inside /></Slow></Suspense>
      <Suspense fallback="..."><Slow name="last" millis={60} /></Suspense>
    </main>
  );
}

export function page(ctx: Ctx): Promise<Response> {
  return drawn(ctx, () => <Shown component={Home} props={{ ctx }} />, []);
}
