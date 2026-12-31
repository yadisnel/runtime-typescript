// @std: ui/render
// The head has nothing of a part that failed, and what waits goes in it when it is known.
// @filename: main.ts
import { chunksOf } from "rt:ui/render";
import type { JSX } from "rt:ui";
import { Failed, FailedLater, Late, Replaced } from "./page.tsx";

async function sent(page: JSX.Element): Promise<string> {
  const chunks: string[] = [];
  for await (const chunk of chunksOf(page)) {
    chunks.push(chunk.replace(/<script>.*<\/script>/, " script"));
  }
  return chunks.join(" | ");
}

export async function run(): Promise<string> {
  const pages = [Failed(), FailedLater(), Replaced(), Late()];
  const lines: string[] = [];
  for (const page of pages) {
    lines.push(await sent(page));
  }
  return lines.join("\n");
}
// @filename: page.tsx
import { ErrorBoundary, Head, type JSX, Meta, Suspense, Title } from "rt:ui";

function Bad(): JSX.Element {
  throw new Error("at once");
}

async function LateBad(): Promise<JSX.Element> {
  await Promise.resolve();
  throw new Error("later");
}

async function LateText(props: { text: string }): Promise<JSX.Element> {
  await Promise.resolve();
  return props.text;
}

function Guard(props: { children: JSX.Element }): JSX.Element {
  return <ErrorBoundary fallback={(error) => <u>{error.message}</u>}>{props.children}</ErrorBoundary>;
}

export function Failed(): JSX.Element {
  return <p><Guard><Title>Order 7</Title><Head><link rel="icon" href="/a.png" /></Head><Bad /></Guard></p>;
}

export function FailedLater(): JSX.Element {
  return <p><Guard><Title>Order 7</Title><Meta name="robots" content="all" /><LateBad /></Guard></p>;
}

export function Replaced(): JSX.Element {
  return (
    <p>
      <Title>Orders</Title>
      <Meta name="description" content="Those of today" />
      <Guard><Title>Order 7</Title><Meta name="description" content="One" /><Bad /></Guard>
    </p>
  );
}

export function Late(): JSX.Element {
  return (
    <p>
      <Title>Orders</Title>
      <Suspense fallback="wait">
        <Title><LateText text="Order 7" /></Title>
        <Head><title data-x="1"><LateText text="b" /></title></Head>
        done
      </Suspense>
    </p>
  );
}
