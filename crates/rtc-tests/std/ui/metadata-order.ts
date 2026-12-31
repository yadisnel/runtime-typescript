// `generateMetadata` begins before the loader ends, and a page that is ready goes without waiting for it.
// @std: ui/page, web/context
// @filename: main.ts
import { Ctx } from "rt:http";
import { page, steps } from "./app.tsx";

export async function run(): Promise<string> {
  const answer = await page(Ctx.of(new Request("https://a.example/"), {}));
  steps.push("the answer begins");
  const text = await answer.text();
  return [...steps, text].join("\n");
}
// @filename: app.tsx
import type { Ctx, Metadata } from "rt:http";
import type { JSX } from "rt:ui";
import { generated, Loaded, loaded, paged, Shown } from "rt:ui/page";

export const steps: string[] = [];

function waited(time: number): Promise<void> {
  return new Promise<void>((resolve) => {
    setTimeout(resolve, time);
  });
}

async function loader(_: Ctx): Promise<string> {
  steps.push("the loader begins");
  await waited(5);
  steps.push("the loader ends");
  return "text";
}

async function generateMetadata(_: Ctx): Promise<Metadata> {
  steps.push("the metadata begin");
  await waited(100);
  steps.push("the metadata end");
  return { title: "Late" };
}

function Page({ data }: { data: string }): JSX.Element {
  return <p>{data}</p>;
}

export function page(ctx: Ctx): Promise<Response> {
  return paged(ctx, () => loaded(ctx, loader, [], []), (from) => (
    <Loaded from={from}>{(data) => <Shown component={Page} props={{ data }} />}</Loaded>
  ), [(parent) => generated(ctx, generateMetadata, [], [], parent)]);
}
