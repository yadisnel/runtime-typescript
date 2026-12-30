// The tags of the results of `cached` and the profiles of `rt.toml`.
// @setting: cache.profiles.news.revalidate=2000000
// @setting: cache.profiles.news.expire=5000000
// @std: cache/tags
import { cached, cacheTag, revalidateTag, updateTag } from "rt:cache";
import { inAction } from "rt:cache/tags";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const lines: string[] = [];

async function failure(f: () => Promise<unknown>): Promise<string> {
  try {
    await f();
    return "no error";
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code ?? ""}` : "no error";
  }
}

let version = 1;
const item = cached(async (id: number) => {
  cacheTag("items", `item ${id}`);
  await sleep(Duration.millis(1));
  return `${id} v${version}`;
});
const page = cached(async (id: number) => `page of ${await item(id)}`, { tags: ["pages"] });

async function changes(): Promise<void> {
  const seen = [await item(1), await item(2)];
  version = 2;
  await revalidateTag("item 1");
  // The old one is given once, and only the one with the tag changes.
  seen.push(await item(1));
  await sleep(Duration.millis(5));
  seen.push(await item(1), await item(2));
  version = 3;
  await inAction.run(true, () => updateTag("items"));
  seen.push(await item(1), await item(2));
  lines.push(seen.join(", "));
}

async function nested(): Promise<void> {
  const seen = [await page(1)];
  version = 4;
  // The page has the tags of what it took.
  await inAction.run(true, async () => {
    await updateTag("item 1");
    seen.push(await page(1));
  });
  // Tags of a result that was already kept go to the page too.
  await item(3);
  seen.push(await page(3));
  version = 5;
  await inAction.run(true, () => updateTag("item 3"));
  seen.push(await page(3));
  lines.push(seen.join(", "));
}

/** A result that begins after a change is kept with what is there now, and not with the old one that a reader gets. */
async function inside(): Promise<void> {
  let isBroken = false;
  const part = cached(async () => {
    if (isBroken) {
      throw new Error("no part");
    }
    return version;
  }, { tags: ["part"] });
  const whole = cached(async (id: number) => `${id} with ${await part()}`);
  version = 10;
  const seen = [await whole(1)];
  version = 11;
  await revalidateTag("part");
  seen.push(await whole(2), await whole(1));
  await sleep(Duration.millis(5));
  seen.push(await whole(1));
  // One that cannot be made leaves the old one.
  isBroken = true;
  await revalidateTag("part");
  seen.push(await whole(3));
  lines.push(seen.join(", "));
}

async function meanwhile(): Promise<void> {
  let runs = 0;
  const slow = cached(
    async () => {
      runs += 1;
      const before = version;
      await sleep(Duration.seconds(1));
      return before;
    },
    { tags: () => ["slow"] },
  );
  const asked = slow();
  await sleep(Duration.millis(500));
  version = 6;
  await revalidateTag("slow");
  // What it read may be the old one, so it is made again before anyone gets it.
  lines.push(`meanwhile: ${await asked} in ${runs} runs, ${await slow()} in ${runs}`);
}

async function profiles(): Promise<void> {
  let runs = 0;
  const news = cached(
    async () => {
      runs += 1;
      return runs;
    },
    { life: { profile: "news" }, tags: ["news"] },
  );
  const seen = [await news()];
  await sleep(Duration.seconds(3));
  seen.push(await news());
  await sleep(Duration.seconds(1));
  seen.push(await news());
  await sleep(Duration.seconds(6));
  seen.push(await news());
  // Somebody gets the old one for the time of the profile at most.
  await revalidateTag("news", { expire: Duration.seconds(1) });
  await sleep(Duration.millis(1500));
  seen.push(await news());
  lines.push(`profile: ${seen.join(" ")}`);
}

async function errors(): Promise<void> {
  const unknown = await failure(async () => cached(async () => 1, { life: { profile: "none" } }));
  const short = Duration.seconds(1);
  const long = Duration.seconds(2);
  const wrong = await failure(async () =>
    cached(async () => 1, { life: { revalidate: long, expire: short } }));
  const negative = await failure(async () =>
    cached(async () => 1, { life: { stale: Duration.seconds(-1) } }));
  const outside = await failure(async () => cacheTag("a"));
  lines.push([unknown, wrong, negative, outside, await failure(() => updateTag("a"))].join(", "));
}

export async function run(): Promise<string> {
  await changes();
  await nested();
  await meanwhile();
  await profiles();
  await inside();
  await errors();
  return lines.join("\n");
}
