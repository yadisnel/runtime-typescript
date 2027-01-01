// A bucket in a folder: what goes in comes out, the lists and the errors.
import { Bytes } from "rt:bytes";
import { HashMap } from "rt:collections";
import { path, readDir, tempDir } from "rt:fs";
import { type ObjectInfo, storage, StorageError } from "rt:storage";
import { Duration, Timestamp } from "rt:time";

const lines: string[] = [];

async function failure(name: string, run: () => Promise<unknown>): Promise<void> {
  try {
    await run();
    lines.push(`${name}: no error`);
  } catch (error) {
    lines.push(`${name}: ${error instanceof StorageError ? `${error.code} ${error.message}` : String(error)}`);
  }
}

function shown(info: ObjectInfo): string {
  const metadata = [...info.metadata].map(([name, value]) => `${name}=${value}`).toSorted();
  const isNow = info.lastModified !== null && info.lastModified.until(Timestamp.now()).totalSeconds() < 60;
  const parts = [info.key, info.size, info.contentType, info.cacheControl, metadata.join("&"), isNow, info.isPrefix];
  return parts.join(" | ");
}

async function* pieces(...texts: string[]): AsyncGenerator<Uint8Array> {
  for (const text of texts) {
    yield new TextEncoder().encode(text);
  }
}

export async function run(): Promise<string> {
  await using dir = await tempDir();
  const bucket = storage.local(dir.path);
  const metadata = new HashMap([["owner", "ana"], ["Place", "Vigo"]]);
  const first = await bucket.put("a/one.txt", "hello", {
    contentType: "text/plain",
    cacheControl: "no-store",
    metadata,
  });
  await bucket.put("a/b/two", Bytes.from([1, 2, 3]));
  await bucket.put("a/b/three", new Uint8Array([4, 5]));
  const { etag } = await bucket.put("four", ReadableStream.from(pieces("he", "", "llo")), { size: 5 });
  lines.push(`the same bytes, the same tag: ${etag === first.etag}`);

  const one = await bucket.get("a/one.txt");
  if (one !== null) {
    lines.push(shown(one), await new Response(one.body).text());
  }
  const part = await bucket.get("a/one.txt", { range: [1, 3] });
  lines.push(part === null ? "none" : `${await new Response(part.body).text()} of ${part.size}`);
  const left = await bucket.get("four");
  await left?.body.cancel();
  const head = await bucket.head("four");
  lines.push(head === null ? "none" : shown(head), String(await bucket.head("five")));
  lines.push(String(await bucket.get("five")));

  await bucket.copy("a/one.txt", "copy");
  const copy = await bucket.head("copy");
  lines.push(copy === null ? "none" : shown(copy));
  for await (const info of bucket.list()) {
    lines.push(`all: ${shown(info)}`);
  }
  for await (const info of bucket.list({ prefix: "a/", delimiter: "/" })) {
    lines.push(`in a/: ${shown(info)}`);
  }
  await bucket.delete("nothing");
  await bucket.delete("copy");
  await bucket.deleteMany([]);
  await bucket.deleteMany(["a/one.txt", "a/b/two", "a/b/three"]);
  const names: string[] = [];
  for await (const info of bucket.list()) {
    names.push(info.key);
  }
  lines.push(`left: ${names.join(" ")}`);

  await failure("no key", () => bucket.put("", "x"));
  await failure("a key out of the folder", () => bucket.get("../x"));
  await failure("a range after the end", () => bucket.get("four", { range: [9, 10] }));
  await failure("a range below zero", () => bucket.get("four", { range: [-2, 2] }));
  await failure("a size below zero", () => bucket.presignPut("four", Duration.minutes(1), { size: -1 }));
  await failure("a limit below zero", () => bucket.presignPost("four", Duration.minutes(1), { maxSize: -1 }));
  await failure("a header of two lines", () => bucket.put("x", "x", { contentType: "a\nb" }));
  await failure("a stream that is short", () => bucket.put("x", ReadableStream.from(pieces("a")), { size: 2 }));
  await failure("a stream that is long", () => bucket.put("x", ReadableStream.from(pieces("abc")), { size: 2 }));
  await failure("a copy of nothing", () => bucket.copy("nothing", "x"));
  await failure("no time", () => bucket.presignGet("four", Duration.ZERO));
  await failure("too long", () => bucket.presignGet("four", Duration.days(8)));
  let files = 0;
  for await (const _ of readDir(path.join(dir.path, "data"))) {
    files += 1;
  }
  lines.push(`files: ${files}`);

  const remote = storage.s3({
    bucket: "photos",
    region: "eu-west-1",
    accessKeyId: "key",
    secretAccessKey: "secret",
  });
  const url = new URL(await remote.presignGet("a b", Duration.minutes(5)));
  lines.push(`${url.origin}${url.pathname} ${url.searchParams.get("X-Amz-Expires")}`);
  const form = await remote.presignPost("a", Duration.minutes(5), { maxSize: 10 });
  lines.push(`${form.url} ${[...form.fields.keys()].toSorted().join(" ")}`);
  await failure("half a key", async () => {
    storage.s3({ bucket: "photos", accessKeyId: "key" });
  });
  return lines.join("\n");
}
