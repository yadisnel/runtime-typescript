// The files that a program answers with (033 FR-009). These requests are of no server, which is who reads their conditions.
import { FsError, mkdir, tempDir, utimes, writeText } from "rt:fs";
import { Ctx, HttpError, serveDir, type ServeDirOptions } from "rt:http";
import { Timestamp } from "rt:time";

const LAST_CHANGE = 784_111_777;

function show(response: Response, names: string[]): string {
  return names.map((name) => `${name}: ${response.headers.get(name)}`).join("\n");
}

async function fill(root: string): Promise<void> {
  await mkdir(`${root}/docs/empty`, { recursive: true });
  await writeText(`${root}/index.html`, "<p>home</p>");
  await writeText(`${root}/a.css`, "a{}");
  await writeText(`${root}/nothing.txt`, "");
  await writeText(`${root}/.env`, "secret");
  await writeText(`${root}/docs/one & two.txt`, "12");
  const changed = Timestamp.fromEpochSeconds(LAST_CHANGE);
  await utimes(`${root}/a.css`, changed, changed);
}

/** What `ctx.file` throws for `path`. */
async function failure(ctx: Ctx, path: string): Promise<string> {
  try {
    await ctx.file(path);
    return "no error";
  } catch (error) {
    if (error instanceof FsError) {
      return `${error.name} ${error.code} ${error.errno}`;
    }
    return error instanceof TypeError ? error.message : "another";
  }
}

async function answers(root: string): Promise<string[]> {
  const ctx = Ctx.of(new Request("https://a.example/x"), {});
  const css = await ctx.file(`${root}/a.css`);
  const named = await ctx.file(`${root}/a.css`, {
    contentType: "text/plain",
    download: "año \"1\"('*).css",
  });
  const twice = await ctx.file(`${root}/a.css`);
  const copy = twice.clone();
  return [
    `${css.status}\n${show(css, ["content-type", "last-modified", "etag"])}`,
    `${await css.text()} ${css.bodyUsed}`,
    show(named, ["content-type", "content-disposition"]),
    `${await copy.text()} ${twice.bodyUsed} ${await twice.text()}`,
    `[${await (await ctx.file(`${root}/nothing.txt`)).text()}]`,
    await failure(ctx, `${root}/none`),
    await failure(ctx, `${root}/docs`),
    await failure(ctx, ""),
  ];
}

async function ask(
  root: string,
  path: string,
  options: ServeDirOptions = {},
  method = "GET",
): Promise<string> {
  const request = new Request(`https://a.example${path}`, { method });
  try {
    const answer = await serveDir(root, options)(Ctx.of(request, {}));
    const headers = show(answer, ["cache-control", "content-type"]);
    return `${method} ${path} ${answer.status}\n${headers}\n${(await answer.text()).trimEnd()}`;
  } catch (error) {
    return error instanceof HttpError
      ? `${method} ${path} ${error.status} ${error.headers.get("allow")}`
      : "another";
  }
}

export async function run(): Promise<string> {
  await using folder = await tempDir();
  const root = folder.path;
  await fill(root);
  const lines = await answers(root);
  lines.push(
    await ask(root, "/"),
    await ask(root, "/a.css", { immutable: true }),
    await ask(root, "/a.css", {}, "HEAD"),
    await ask(root, "/a.css", {}, "POST"),
    await ask(root, "/docs/one%20%26%20two.txt"),
    await ask(root, "/docs"),
    await ask(root, "/docs", { listing: true }),
    await ask(root, "/docs/", { listing: true }),
    await ask(root, "/", { index: "a.css" }),
  );
  const refused = ["/a.css/", "/none", "/.env", "/docs%2f..%2f.env", "/docs//a", "/a%00.css", "/docs%5ca"];
  for (const path of refused) {
    lines.push(await ask(root, path, { listing: true }));
  }
  return lines.join("\n");
}
