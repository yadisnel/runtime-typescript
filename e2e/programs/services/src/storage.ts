// `rt:storage` against a server that speaks S3.
import { HashMap } from "rt:collections";
import { hash } from "rt:crypto";
import { type Bucket, type ObjectInfo, storage, StorageError } from "rt:storage";
import { Duration, Timestamp } from "rt:time";

const FIVE_MINUTES = Duration.minutes(5);
const PIECE = 1024 * 1024;
/** More than a part of an upload, which S3 wants of 5 MiB. */
const PIECES = 12;
/** More than a page of a list. */
const MANY = 1005;

function open(endpoint: string, bucket = "files", secretAccessKey = "minio-secret"): Bucket {
  return storage.s3({
    endpoint,
    bucket,
    region: "us-east-1",
    accessKeyId: "minio",
    secretAccessKey,
    forcePathStyle: true,
  });
}

function shown(info: ObjectInfo): string {
  const metadata = [...info.metadata].map(([name, value]) => `${name}=${value}`).toSorted();
  const isNow =
    info.lastModified !== null && info.lastModified.until(Timestamp.now()).totalSeconds() < 60;
  const parts = [
    info.key,
    info.size,
    info.contentType,
    info.cacheControl,
    metadata.join("&"),
    isNow,
    info.isPrefix,
  ];
  return parts.join(" | ");
}

async function failure(run: () => Promise<unknown>): Promise<string> {
  try {
    await run();
    return "no error";
  } catch (error) {
    return error instanceof StorageError ? error.code : String(error);
  }
}

async function names(bucket: Bucket, prefix: string, delimiter = ""): Promise<string> {
  const found: string[] = [];
  for await (const info of bucket.list({ prefix, delimiter })) {
    found.push(info.key);
  }
  return found.join(" ");
}

async function textOf(bucket: Bucket, key: string, range?: [i64, i64]): Promise<string> {
  const object = await bucket.get(key, range === undefined ? {} : { range });
  return object === null ? "nothing" : await new Response(object.body).text();
}

/** What goes in comes out, with its headers, and the lists have it. */
export async function objects(endpoint: string): Promise<string[]> {
  const bucket = open(endpoint);
  const lines: string[] = [];
  const metadata = new HashMap([["owner", "ana"]]);
  const options = { contentType: "text/plain", cacheControl: "no-store", metadata };
  const { etag } = await bucket.put("o/one.txt", "hello", options);
  const head = await bucket.head("o/one.txt");
  lines.push(head === null ? "nothing" : shown(head), String(head?.etag === etag));
  lines.push(await textOf(bucket, "o/one.txt"), await textOf(bucket, "o/one.txt", [1, 3]));
  const odd = "o/ñ a+b/é%20&=?.txt";
  await bucket.put(odd, "odd");
  lines.push(await textOf(bucket, odd));
  await bucket.copy(odd, "o/copy ñ");
  lines.push(await textOf(bucket, "o/copy ñ"));
  lines.push(await names(bucket, "o/"), await names(bucket, "o/", "/"));
  await bucket.put("o/empty", "");
  lines.push(`empty: ${(await bucket.head("o/empty"))?.size ?? -1}`);
  const [none, noHead] = [await bucket.get("o/none"), await bucket.head("o/none")];
  lines.push(`${none?.size ?? null} ${noHead?.size ?? null}`);
  await bucket.delete("o/none");
  await bucket.deleteMany(["o/one.txt", odd, "o/copy ñ", "o/empty"]);
  lines.push(`left: ${await names(bucket, "o/")}`);
  return lines;
}

async function* pieces(): AsyncGenerator<Uint8Array> {
  for (let at = 0; at < PIECES; at += 1) {
    yield new Uint8Array(PIECE).fill(at + 1);
  }
}

/** A stream of an unknown length, which goes in parts. */
export async function parts(endpoint: string): Promise<string[]> {
  const bucket = open(endpoint);
  const expected = hash.stream("sha256");
  for await (const piece of pieces()) {
    expected.update(piece);
  }
  await bucket.put("p/large", ReadableStream.from(pieces()));
  const large = await bucket.get("p/large");
  const found = hash.stream("sha256");
  for await (const chunk of large?.body ?? ReadableStream.from([])) {
    found.update(chunk);
  }
  const isSame = found.digest().toHex() === expected.digest().toHex();
  const failed = await failure(() => bucket.put("p/broken", ReadableStream.from(broken())));
  const left = await names(bucket, "p/");
  await bucket.delete("p/large");
  return [`${large?.size ?? -1} ${isSame}`, failed, left];
}

/** A stream that fails when a part has already gone. */
async function* broken(): AsyncGenerator<Uint8Array> {
  yield* pieces();
  throw new Error("the end of the source");
}

/** A list of several pages, and the delete of more keys than one request takes. */
export async function pages(endpoint: string): Promise<string[]> {
  const bucket = open(endpoint);
  const keys = Array.from({ length: MANY }, (_, at) => `m/${at.toString().padStart(4, "0")}`);
  await Promise.all(keys.map((key) => bucket.put(key, key)));
  const isWhole = await names(bucket, "m/") === keys.join(" ");
  await bucket.deleteMany(keys);
  return [String(isWhole), `left: ${await names(bucket, "m/")}`];
}

/** The addresses that let a browser in, and what they do not let. */
export async function signed(endpoint: string): Promise<string[]> {
  const bucket = open(endpoint);
  const lines: string[] = [];
  const put = await bucket.presignPut("s/a b.txt", FIVE_MINUTES, {
    contentType: "text/plain",
    size: 5,
  });
  const sending = async (body: string, type: string): Promise<string> => {
    const response = await fetch(put, { method: "PUT", body, headers: { "content-type": type } });
    await response.text();
    return String(response.status);
  };
  lines.push(
    [await sending("hello!", "text/plain"), await sending("hello", "text/html")].join(" "),
  );
  lines.push(await sending("hello", "text/plain"));
  const get = await bucket.presignGet("s/a b.txt", FIVE_MINUTES);
  lines.push(await (await fetch(get)).text());
  const other = await fetch(get.replace("a%20b", "other"));
  await other.text();
  lines.push(String(other.status));

  const posting = async (key: string, body: string, type: string): Promise<string> => {
    const { url, fields } = await bucket.presignPost("s/form", FIVE_MINUTES, {
      maxSize: 8,
      contentTypePrefix: "image/",
    });
    const form = new FormData();
    for (const [name, value] of fields) {
      form.append(name, name === "key" ? key : value);
    }
    form.append("content-type", type);
    form.append("file", new Blob([body], { type }), "photo.png");
    const response = await fetch(url, { method: "POST", body: form });
    await response.text();
    return String(response.status);
  };
  lines.push(await posting("s/form", "12345678", "image/png"));
  lines.push(await posting("s/form", "123456789", "image/png"));
  lines.push(await posting("s/form", "1234", "text/html"));
  lines.push(await posting("s/another", "1234", "image/png"));
  lines.push(await textOf(bucket, "s/form"), await names(bucket, "s/"));
  await bucket.deleteMany(["s/a b.txt", "s/form"]);
  return lines;
}

/** What the server refuses. */
export async function refused(endpoint: string): Promise<string[]> {
  return [
    await failure(() => open(endpoint, "files", "another-secret").put("x", "x")),
    await failure(() => open(endpoint, "no-such-bucket").put("x", "x")),
    await failure(() => open(endpoint).copy("none", "x")),
  ];
}
