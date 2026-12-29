// @std: ui/render
// A page is sent before what it waits for, and each block when it is ready, in any order (042 FR-004, FR-005).
// @filename: main.ts
import { chunksOf } from "rt:ui/render";
import { renderToString } from "rt:ui";
import { Page, release } from "./page.tsx";

export async function run(): Promise<string> {
  const lines: string[] = [];
  let place = 0;
  const releases = ["slow", "", "fast", "inner", ""];
  for await (const chunk of chunksOf(Page())) {
    // The script of the first block has the function of all.
    const start = chunk.indexOf("$rs=");
    const end = chunk.indexOf("};", start);
    lines.push(start < 0 ? chunk : `${chunk.slice(0, start)}(${end + 2 - start < 300})${chunk.slice(end + 2)}`);
    release(releases[place] ?? "");
    place += 1;
  }
  const whole = renderToString(Page());
  for (const name of releases) {
    release(name);
    await Promise.resolve();
  }
  release("inner");
  lines.push(await whole);
  return lines.join("\n");
}
// @filename: page.tsx
import { ErrorBoundary, Head, type JSX, Meta, resource, Suspense, Title } from "rt:ui";

const waiting = new Map<string, () => void>();

export function release(name: string): void {
  waiting.get(name)?.();
}

function wait(name: string): Promise<string> {
  const { promise, resolve } = Promise.withResolvers<string>();
  waiting.set(name, () => resolve(name));
  return promise;
}

async function Late(props: { name: string; children?: JSX.Element }): Promise<JSX.Element> {
  const name = await wait(props.name);
  return <p>{name}<Title>{name} title</Title>{props.children}</p>;
}

function Failed(): JSX.Element {
  const [value] = resource(() => 1, async (n): Promise<string> => {
    throw new Error(`no ${n}`);
  });
  return <b>{value()}</b>;
}

function Data(): JSX.Element {
  const [first] = resource(() => 1, async (n) => n + 1);
  const [second] = resource(() => 2, async (n) => n * 2);
  return <b>{first()}{second()}</b>;
}

export function Page(): JSX.Element {
  return (
    <html lang="es">
      <head><meta charset="utf-8" /></head>
      <body>
        <Title>First</Title>
        <Meta name="description" content="old" />
        <Meta name="description" content="new" />
        <Head><link rel="icon" href="/i.png" /></Head>
        <Suspense fallback={<i>wait</i>}>
          <Late name="fast"><Suspense fallback="inside"><Late name="inner" /></Suspense></Late>
        </Suspense>
        <Suspense fallback="slow...">a<Late name="slow" /></Suspense>
        <Suspense fallback="data"><Data /></Suspense>
        <ErrorBoundary fallback={(error) => <u>{error.message}</u>}>
          <Suspense fallback="failed">before<Failed /></Suspense>
        </ErrorBoundary>
      </body>
    </html>
  );
}
