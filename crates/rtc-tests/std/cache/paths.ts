// `revalidatePath`: the requests of a path that begin after it take no result from before.
// @std: web/drafts, cache/tags
// @filename: main.ts
import { cached, revalidatePath } from "rt:cache";
import { change, changeAll, elsewhere } from "rt:cache/tags";
import { Ctx } from "rt:http";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";
import { drafts } from "rt:web/drafts";
import { html } from "./part.tsx";

const lines: string[] = [];
let version = 0;

const data = cached(async (id: number) => {
  version += 1;
  return `${id} v${version}`;
});
// Its result is made of another one, which is old too.
const outer = cached(async (id: number) => `<${await data(id)}>`);

/** What a request of `path` gets. */
async function seen<T>(path: string, make: () => Promise<T>): Promise<T> {
  const end = drafts.begin?.(Ctx.of(new Request(`https://a.example${path}`), {}));
  try {
    return await make();
  } finally {
    end?.();
  }
}

/** The versions that the requests of `paths` get, one after another. */
async function versions(paths: readonly string[]): Promise<string> {
  const all: string[] = [];
  for (const path of paths) {
    all.push(`${path} ${await seen(path, () => outer(1))}`);
  }
  return all.join(", ");
}

async function failure(path: string): Promise<string> {
  try {
    await revalidatePath(path);
    return "no error";
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}: ${error.message}` : "another";
  }
}

export async function run(): Promise<string> {
  const told: string[] = [];
  elsewhere.push(async (tag) => {
    told.push(tag);
  });
  lines.push(await versions(["/blog", "/blog/a"]));
  await revalidatePath("/blog");
  // The other path takes the old one until the first has made it again.
  lines.push(await versions(["/blog/a", "/blog/", "/blog/a", "/blog?page=2"]));
  await revalidatePath("/blog", "layout");
  lines.push(await versions(["/", "/blogs", "/blog/a/b", "/blog"]));
  await revalidatePath("/caf\u00e9/");
  lines.push(await versions(["/cafe", "/caf%C3%A9"]));
  await revalidatePath("/blog/[slug]");
  lines.push(await versions(["/blog", "/blog/a/b", "/blog/a", "/blog/b"]));
  await revalidatePath("/[lang]/docs", "layout");
  lines.push(await versions(["/es", "/es/doc", "/es/docs/x/y"]));
  await revalidatePath("/files/[...path]");
  lines.push(await versions(["/files", "/files/a/b"]));
  await revalidatePath("/help/[[...path]]");
  lines.push(await versions(["/helper", "/", "/help", "/help/a/b"]));
  await revalidatePath("/[slug]");
  await revalidatePath("/[...path]");
  lines.push(await versions(["/"]));
  await revalidatePath("/", "layout");
  lines.push(await versions(["/any/path", "/another"]));

  // One that began before the change is not given to those that begin after it.
  let runs = 0;
  const slow = cached(async () => {
    runs += 1;
    const own = runs;
    await sleep(Duration.millis(100));
    return own;
  });
  const early = seen("/slow", () => slow());
  await sleep(Duration.millis(50));
  await revalidatePath("/slow");
  const both = await Promise.all([seen("/slow", () => slow()), seen("/slow", () => slow())]);
  lines.push(`early ${await early}, later ${both.join(" ")}, then ${await seen("/slow", () => slow())}, ${runs} runs`);

  const part = (): Promise<string> => seen("/part", () => html());
  const before = await part();
  await revalidatePath("/part");
  lines.push(`${before}, ${await part()}, ${await part()}`);

  // What another process says of a path comes as its tag.
  const [first = ""] = told;
  change(first, 0);
  lines.push(await versions(["/none", "/blog"]));
  changeAll();
  lines.push(await versions(["/none", "/blog"]));
  // With more paths than a core remembers, every path is taken as changed.
  for (let id = 0; id <= 1000; id += 1) {
    change(`rt:page /[id]/${id}`, 0);
  }
  lines.push(await versions(["/none", "/blog"]));
  for (let id = 0; id <= 10_000; id += 1) {
    change(`rt:page /item/${id}`, 0);
  }
  lines.push(await versions(["/none", "/blog"]));
  lines.push(`${told.length} told`, await failure("blog"), await failure("//a.example/blog"), await failure(""));
  return lines.join("\n");
}
// @filename: part.tsx
import { cachedComponent } from "rt:cache";
import { type JSX, renderToString } from "rt:ui";

let version = 0;

function Part({ name }: { name: string }): JSX.Element {
  version += 1;
  return <b>{name} v{version}</b>;
}

const Kept = cachedComponent(Part);

export async function html(): Promise<string> {
  return await renderToString(<Kept name="part" />);
}
