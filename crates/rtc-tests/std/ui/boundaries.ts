// @std: ui/render
// A block that an `ErrorBoundary` leaves out with its content is not sent (042 FR-004, FR-010).
// @filename: main.ts
import { chunksOf } from "rt:ui/render";
import type { JSX } from "rt:ui";
import { After, Inside, Kept, Sync } from "./page.tsx";

async function sent(page: JSX.Element): Promise<string> {
  const chunks: string[] = [];
  for await (const chunk of chunksOf(page)) {
    chunks.push(chunk.replace(/<script>.*<\/script>/, " script"));
  }
  return chunks.join(" | ");
}

export async function run(): Promise<string> {
  return [await sent(Sync()), await sent(After()), await sent(Inside()), await sent(Kept())].join("\n");
}
// @filename: page.tsx
import { ErrorBoundary, type JSX, Suspense } from "rt:ui";

async function Late(props: { name: string }): Promise<JSX.Element> {
  await Promise.resolve();
  return <b>{props.name}</b>;
}

function Bad(): JSX.Element {
  throw new Error("at once");
}

async function LateBad(): Promise<JSX.Element> {
  await Promise.resolve();
  throw new Error("later");
}

function Guard(props: { children: JSX.Element }): JSX.Element {
  return <ErrorBoundary fallback={(error) => <u>{error.message}</u>}>{props.children}</ErrorBoundary>;
}

export function Sync(): JSX.Element {
  return <p><Guard><Suspense fallback="wait"><Late name="a" /></Suspense><Bad /></Guard></p>;
}

export function After(): JSX.Element {
  return <p><Guard><Suspense fallback="wait"><Late name="a" /></Suspense><LateBad /></Guard></p>;
}

export function Inside(): JSX.Element {
  return (
    <p>
      <Guard>
        <Suspense fallback="outer"><Suspense fallback="inner"><Late name="a" /></Suspense><LateBad /></Suspense>
      </Guard>
    </p>
  );
}

export function Kept(): JSX.Element {
  return <p><Guard><Suspense fallback="wait"><Late name="a" /></Suspense></Guard></p>;
}
