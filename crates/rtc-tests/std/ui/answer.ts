// A page is the body of an answer of `Ctx` (042 FR-001, FR-003).
// @filename: main.ts
import { Ctx } from "rt:http";
import { renderToString } from "rt:ui";
import { Item } from "./page.tsx";

export async function run(): Promise<string> {
  const ctx = Ctx.of(new Request("https://a.example/items/<7>?tag=a&tag=b"), { item: "<7>" });
  const answer = ctx.html(await renderToString(Item({ id: ctx.params.item, tags: ctx.url.searchParams.getAll("tag") })));
  return `${answer.status} ${answer.headers.get("content-type")} ${await answer.text()}`;
}
// @filename: page.tsx
import { For, type JSX } from "rt:ui";

export function Item(props: { id: string; tags: string[] }): JSX.Element {
  return (
    <html>
      <body>
        <h1 title={props.id}>{props.id}</h1>
        <ul><For each={props.tags}>{(tag) => <li>{tag}</li>}</For></ul>
      </body>
    </html>
  );
}
