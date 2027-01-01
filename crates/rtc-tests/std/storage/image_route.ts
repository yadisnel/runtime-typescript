// `imageRoute`: the formats, the folder of the images, what changes and what is refused.
import { Bytes } from "rt:bytes";
import { HashMap } from "rt:collections";
import { path, readDir, tempDir } from "rt:fs";
import { HttpError } from "rt:http";
import { image, imageRoute, type ImageRouteOptions, storage } from "rt:storage";
import { replaceClock } from "rt:time/clock";
import { mockFetch } from "rt:test";
import { Ctx } from "rt:web/context";

const DRAWING =
  "iVBORw0KGgoAAAANSUhEUgAAAAgAAAAECAIAAAA8r+mnAAAAFElEQVR42mP4z8AAR0jM/wzUkwAAOn4f4diWpaUAAAAASUVORK5CYII=";
const lines: string[] = [];

async function countOf(folder: string): Promise<number> {
  let count = 0;
  for await (const { kind, name } of readDir(folder)) {
    count += kind === "dir" ? await countOf(path.join(folder, name)) : 1;
  }
  return count;
}

export async function run(): Promise<string> {
  await using dir = await tempDir();
  const clock: { nanos: i64 } = { nanos: 0 };
  replaceClock({ now: () => clock.nanos, monotonic: () => clock.nanos });
  const drawing = Bytes.from(Uint8Array.fromBase64(DRAWING));
  const bucket = storage.local(path.join(dir.path, "bucket"));
  const cacheDir = path.join(dir.path, "images");
  await bucket.put("drawing", drawing);
  await bucket.put("photo", await image.transform(drawing, { format: "jpeg" }));
  await bucket.put("text", "no image");
  const options: ImageRouteOptions = {
    source: bucket,
    widths: [4, 100],
    cacheDir,
    maxBytes: 5000,
    allowRemote: ["images.example", "https://other.example/photos/"],
  };
  let route = imageRoute(options);

  async function ask(name: string, query: string, accept: string, method = "GET"): Promise<void> {
    const request = new Request(`https://a.example/_rt/img?${query}`, { method, headers: { accept } });
    try {
      const response = await route(Ctx.of(request, {}));
      const found = image.probe(Bytes.from(await response.bytes()));
      const size = found === null ? "none" : `${found.format} ${found.width}x${found.height}`;
      const headers = ["content-type", "vary", "cache-control"].map((one) => response.headers.get(one));
      lines.push(`${name}: ${size} ${headers.join(" | ")}`);
    } catch (error) {
      if (!(error instanceof HttpError)) {
        throw error;
      }
      lines.push(`${name}: ${error.status} ${error.message}`);
    }
  }

  await ask("avif", "src=drawing&w=4", "image/avif,image/webp,*/*");
  await ask("webp", "src=drawing&w=4", "image/avif;q=0, image/webp;q=0.8");
  await ask("neither", "src=drawing&w=4", "*/*");
  await ask("neither, of a photo", "src=photo&w=4", "");
  await ask("no wider", "src=drawing&w=100", "image/webp");
  lines.push(`files: ${await countOf(cacheDir)}`);
  await Promise.all([
    ask("two at once", "src=photo&w=100", "image/webp"),
    ask("two at once", "src=photo&w=100", "image/webp"),
  ]);
  await ask("from the folder", "src=photo&w=100", "image/webp");
  lines.push(`files: ${await countOf(cacheDir)}`);

  await ask("no width", "src=drawing", "");
  await ask("another width", "src=drawing&w=5", "");
  await ask("two sources", "src=drawing&src=photo&w=4", "");
  await ask("no image", "src=text&w=4", "");
  await ask("nothing", "src=none&w=4", "");
  await ask("a key out of the bucket", "src=../x&w=4", "");
  await ask("another method", "src=drawing&w=4", "", "POST");
  await bucket.put("large", Bytes.concat([drawing, Bytes.from(new Uint8Array(5000))]));
  await ask("a large file", "src=large&w=4", "");

  await bucket.put("drawing", await image.transform(drawing, { width: 2 }));
  await ask("as it was for a while", "src=drawing&w=100", "image/webp");
  clock.nanos += 60_000_000_000;
  await ask("as it is", "src=drawing&w=100", "image/webp");
  // A program that starts again knows no tag of before.
  await bucket.put("drawing", await image.transform(drawing, { width: 3 }));
  route = imageRoute(options);
  await ask("after a start", "src=drawing&w=100", "image/webp");
  lines.push(`files: ${await countOf(cacheDir)}`);
  await bucket.delete("drawing");
  clock.nanos += 60_000_000_000;
  await ask("when it is gone", "src=drawing&w=100", "image/webp");
  lines.push(`files: ${await countOf(cacheDir)}`);

  const answered = ({ url }: Request): Response => {
    if (url.endsWith("gone")) {
      return new Response(null, { status: 404 });
    }
    if (url.endsWith("broken")) {
      return new Response(null, { status: 500 });
    }
    const size = url.endsWith("large") ? 6000 : 0;
    const body = Bytes.concat([drawing, Bytes.from(new Uint8Array(size))]).toUint8Array();
    return new Response(body, { headers: { etag: "x" } });
  };
  const servers = mockFetch(new HashMap([["*", answered]]));
  const places = [
    "https://images.example/a.png",
    "https://other.example/photos/a.png",
    "https://other.example/a.png",
    "http://images.example/a.png",
    "https://images.example:8443/a.png",
    "https://images.example/gone",
    "https://images.example/broken",
    "https://images.example/large",
    "file:///etc/passwd",
  ];
  for (const place of places) {
    await ask(place, `src=${encodeURIComponent(place)}&w=4`, "image/webp");
  }
  servers.restore();
  replaceClock(null);
  return lines.join("\n");
}
