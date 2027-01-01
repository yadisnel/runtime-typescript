// `cachedComponent`: the HTML of a component is made once for the same props.
// @filename: main.ts
import { revalidateTag } from "rt:cache";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";
import { islands, page } from "./page.tsx";

export async function run(): Promise<string> {
  const lines = [await page("a <b>"), await page("a <b>"), await page("c")];
  await revalidateTag("card c");
  await page("c");
  await sleep(Duration.millis(5));
  lines.push(await page("c"), await page("a <b>"));
  // The page has the module that starts the islands once, and the ones that the browser loads at once.
  lines.push(await islands(), await islands());
  return lines.join("\n");
}
// @filename: page.tsx
import { cachedComponent } from "rt:cache";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";
import { island, Meta, renderToString, Title } from "rt:ui";

let made = 0;

const Card = cachedComponent(async ({ name }: { name: string }) => {
  made += 1;
  const own = made;
  await sleep(Duration.millis(1));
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

const Live = island(({ name }: { name: string }) => <b>{name}</b>, {}, "/_a/rt.js#/_a/a.js#Live");
const Seen = island(() => <i>seen</i>, { load: "visible" }, "/_a/rt.js#/_a/b.js#Seen");
const First = cachedComponent(({ name }: { name: string }) => <p><Live name={name} /><Seen /></p>);
const Second = cachedComponent(({ name }: { name: string }) => <div><Live name={name} /></div>);

export async function islands(): Promise<string> {
  return await renderToString(<main><First name="x" /><Second name="y" /></main>);
}
