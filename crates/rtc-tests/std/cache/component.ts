// `cachedComponent` (066): the HTML of a component is made once for the same props.
// @filename: main.ts
import { revalidateTag } from "rt:cache";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";
import { page } from "./page.tsx";

export async function run(): Promise<string> {
  const lines = [await page("a <b>"), await page("a <b>"), await page("c")];
  await revalidateTag("card c");
  await page("c");
  await sleep(Duration.milliseconds(5));
  lines.push(await page("c"), await page("a <b>"));
  return lines.join("\n");
}
// @filename: page.tsx
import { cachedComponent } from "rt:cache";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";
import { Meta, renderToString, Title } from "rt:ui";

let made = 0;

const Card = cachedComponent(async ({ name }: { name: string }) => {
  made += 1;
  const own = made;
  await sleep(Duration.milliseconds(1));
  return (
    <article>
      <Title>{name}</Title>
      <Meta name="description" content={`about ${name}`} />
      {name} {own}
    </article>
  );
}, { tags: ({ name }) => [`card ${name}`] });

export async function page(name: string): Promise<string> {
  return await renderToString(<main><Card name={name} /></main>);
}
