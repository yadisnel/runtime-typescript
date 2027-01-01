// The signed addresses of a bucket in a folder, asked without a server.
import { tempDir } from "rt:fs";
import { type Ctx, HttpError } from "rt:http";
import { localRoute, storage } from "rt:storage";
import { Duration } from "rt:time";
import { Ctx as Context } from "rt:web/context";

const TIME = Duration.minutes(5);
const lines: string[] = [];

export async function run(): Promise<string> {
  await using dir = await tempDir();
  const bucket = storage.local(dir.path, { url: "/files" });
  const route = localRoute(bucket);

  async function ask(name: string, url: string, init: RequestInit = {}): Promise<void> {
    const request = new Request(new URL(url, "https://a.example"), init);
    const ctx: Ctx = Context.of(request, {});
    ctx.rest$ = ctx.url.pathname.split("/").slice(2).map(decodeURIComponent);
    try {
      const response = await route(ctx);
      const names = ["content-type", "content-length", "content-security-policy", "content-disposition"];
      const headers = names.map((one) => response.headers.get(one) ?? "-");
      lines.push(`${name}: ${response.status} ${headers.join(" | ")} ${await response.text()}`);
    } catch (error) {
      if (!(error instanceof HttpError)) {
        throw error;
      }
      lines.push(`${name}: ${error.status} ${error.message}`);
    }
  }

  const put = await bucket.presignPut("a b/c.txt", TIME, { contentType: "text/plain", size: 5 });
  const headers = { "content-type": "text/plain" };
  await ask("another type", put, { method: "PUT", body: "hello" });
  await ask("more bytes", put, { method: "PUT", body: "hello!", headers });
  await ask("fewer bytes", put, { method: "PUT", body: "hell", headers });
  await ask("no body", put, { method: "PUT", headers });
  lines.push(String(await bucket.head("a b/c.txt")));
  await ask("an upload", put, { method: "PUT", body: "hello", headers });
  await ask("a read with the address of an upload", put);

  const get = await bucket.presignGet("a b/c.txt", TIME);
  await ask("a read", get);
  await ask("its headers", get, { method: "HEAD" });
  await ask("another object", get.replace("c.txt", "d.txt"));
  await ask("no signature", "/files/a%20b/c.txt");
  await ask("an object that is not there", await bucket.presignGet("none", TIME));
  await ask("another method", get, { method: "DELETE" });

  const { url, fields } = await bucket.presignPost("photo", TIME, {
    maxSize: 4,
    contentTypePrefix: "image/",
  });
  async function send(name: string, content: string, changes: [string, string][]): Promise<void> {
    const form = new FormData();
    for (const [field, value] of fields) {
      form.set(field, value);
    }
    form.set("Content-Type", "image/png");
    for (const [field, value] of changes) {
      form.set(field, value);
    }
    if (content !== "") {
      form.set("file", new File([content], "photo.png"));
    }
    await ask(name, url, { method: "POST", body: form });
  }
  await send("a form", "png", []);
  await send("a large file", "large", []);
  await send("a form with another key", "png", [["key", "other"]]);
  await send("a form with another type", "png", [["Content-Type", "text/html"]]);
  await send("a form with another policy", "png", [["policy", "e30"]]);
  await send("a form without a file", "", []);
  await ask("the photo", await bucket.presignGet("photo", TIME));
  await bucket.put("drawing", "<svg/>", { contentType: "image/svg+xml" });
  await ask("a drawing, which may have code", await bucket.presignGet("drawing", TIME));
  await bucket.put("other", "jpg", { contentType: "Image/JPEG; q=1" });
  await ask("a type with a parameter", await bucket.presignGet("other", TIME));
  await bucket.put("two", "jpg", { contentType: "image/png;,text/html" });
  await ask("two types", await bucket.presignGet("two", TIME));
  return lines.join("\n");
}
