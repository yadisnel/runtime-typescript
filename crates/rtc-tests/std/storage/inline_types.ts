// @setting: storage.inline_types=text/plain
// The types that a browser shows are only the ones of the project when it gives some (056 FR-012).
import { tempDir } from "rt:fs";
import { type Ctx } from "rt:http";
import { localRoute, storage } from "rt:storage";
import { Duration } from "rt:time";
import { Ctx as Context } from "rt:web/context";

export async function run(): Promise<string> {
  await using dir = await tempDir();
  const bucket = storage.local(dir.path);
  const route = localRoute(bucket);
  const disposition = async (contentType: string): Promise<string> => {
    await bucket.put("a", "content", { contentType });
    const url = await bucket.presignGet("a", Duration.minutes(5));
    const ctx: Ctx = Context.of(new Request(new URL(url, "https://a.example")), {});
    ctx.rest$ = ["a"];
    return (await route(ctx)).headers.get("content-disposition") ?? "shown";
  };
  return [await disposition("text/plain"), await disposition("image/png")].join("\n");
}
