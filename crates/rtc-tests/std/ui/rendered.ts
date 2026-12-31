// The answer with a page that is not of a route, and the elements of its head.
// @filename: main.ts
import { Ctx } from "rt:http";
import { render, unsafeHTML } from "rt:ui";
import { Heads, Later } from "./page.tsx";

async function shown(answer: Response): Promise<string> {
  const { status, headers } = answer;
  return `${status} ${headers.get("content-type")} ${headers.get("x-a")} ${await answer.text()}`;
}

export async function run(): Promise<string> {
  const lines = [
    await shown(render(Heads())),
    await shown(render("none", { status: 404, headers: { "x-a": "1" } })),
    await shown(render(unsafeHTML("<b>a</b>"), { headers: [["content-type", "application/xhtml+xml"]] })),
    await shown(render(Later())),
    await shown(render(Later(), { ctx: Ctx.of(new Request("https://a.example/"), {}), stream: false })),
  ];
  const parts: string[] = [];
  const decoder = new TextDecoder();
  for await (const part of render(Later(), { ctx: Ctx.of(new Request("https://a.example/"), {}) }).body ?? []) {
    parts.push(decoder.decode(part));
  }
  lines.push(`${parts.length > 1} ${parts[0] ?? ""}`, String(parts.slice(1).join("").includes("<p>late</p>")));
  return lines.join("\n");
}
// @filename: page.tsx
import { type JSX, Meta, Suspense, Title } from "rt:ui";

export function Heads(): JSX.Element {
  return (
    <html>
      <head><title>first</title></head>
      <body>
        <Meta charset="utf-8" />
        <Meta property="og:title" content="old" />
        <Meta name="og:title" content="by its name" />
        <Meta property="og:type" content="book" />
        <Meta property="og:title" content="new" />
        <Meta charset="utf-8" />
        <Meta httpEquiv="refresh" content="5" />
        <Meta httpEquiv="refresh" content="9" />
      </body>
    </html>
  );
}

async function Late(): Promise<JSX.Element> {
  await Promise.resolve();
  return <p>late</p>;
}

export function Later(): JSX.Element {
  return <main><Title>t</Title><Suspense fallback="wait"><Late /></Suspense></main>;
}
