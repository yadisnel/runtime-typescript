// @std: ui/page, web/context
// Two pages that wait at the same time on one core: each component finds the request of its own page when it starts,
// when it runs again and inside what it gives, and one that throws leaves nothing to the next.
// @filename: main.ts
import { Ctx } from "rt:http";
import { asked, page, release, unguarded } from "./page.tsx";

function context(path: string): Ctx {
  return Ctx.of(new Request(`https://a.example${path}`), {});
}

/** Waits until a component asks for `name`, and gives it. */
async function give(name: string): Promise<void> {
  while (!release(name)) {
    await new Promise<void>((resolve) => {
      setTimeout(() => resolve(), 0);
    });
  }
}

export async function run(): Promise<string> {
  const one = page(context("/one"), "one");
  const two = page(context("/two"), "two");
  // Each one goes on while the other waits.
  for (const name of ["two", "one", "one again", "two late", "two again", "one late"]) {
    await give(name);
  }
  const lines = [await one, await two, asked()];
  try {
    lines.push(await unguarded(context("/three")));
  } catch (error) {
    lines.push(error instanceof Error ? `thrown: ${error.message}` : "another");
  }
  lines.push(asked());
  return lines.join("\n");
}
// @filename: page.tsx
import type { Ctx } from "rt:http";
import { ErrorBoundary, type JSX, resource, Suspense, usePathname } from "rt:ui";
import { drawn } from "rt:ui/page";

const waiting = new Map<string, () => void>();

/** Gives `name` to who waits for it; whether somebody did. */
export function release(name: string): boolean {
  const resolve = waiting.get(name);
  resolve?.();
  return waiting.delete(name);
}

function wait(name: string): Promise<string> {
  const { promise, resolve } = Promise.withResolvers<string>();
  waiting.set(name, () => resolve(name));
  return promise;
}

/** What code that is in no component reads when it asks for the page. */
export function asked(): string {
  try {
    return usePathname()();
  } catch (error) {
    return error instanceof Error ? `${error.code}` : "another";
  }
}

function Here(): JSX.Element {
  const path = usePathname();
  return <i>{path()}</i>;
}

function Bad(): JSX.Element {
  const path = usePathname();
  throw new Error(`bad ${path()}`);
}

/** Runs three times: it stops at each of the two values. */
function Data(props: { name: string }): JSX.Element {
  const before = usePathname();
  const [first] = resource(() => props.name, (name) => wait(name));
  const start = first();
  const [second] = resource(() => `${start} again`, (name) => wait(name));
  const end = second();
  const after = usePathname();
  return <b>{before()} {start} {end} {after()}<Here /></b>;
}

async function Late(props: { name: string }): Promise<JSX.Element> {
  const before = usePathname();
  const name = await wait(props.name);
  return <u>{before()} {name} {asked()}<Here /></u>;
}

export async function page(ctx: Ctx, name: string): Promise<string> {
  const response = await drawn(ctx, () => (
    <main>
      <Here />
      <ErrorBoundary fallback={(error) => <s>{error.message}<Here /></s>}><Here /><Bad /></ErrorBoundary>
      <Here />
      <Suspense fallback="data"><Data name={name} /><Here /></Suspense>
      <Suspense fallback="late"><Late name={`${name} late`} /><Here /></Suspense>
      <Here />
    </main>
  ), []);
  return `${response.status} ${await response.text()}`;
}

/** A page whose component throws with nothing around it. */
export async function unguarded(ctx: Ctx): Promise<string> {
  const response = await drawn(ctx, () => <main><Here /><Bad /></main>, []);
  return `${response.status} ${await response.text()}`;
}
