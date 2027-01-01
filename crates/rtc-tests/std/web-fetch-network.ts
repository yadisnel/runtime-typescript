// @http
// `fetch` over the network, against the server of the test: its client may connect to this machine, and that
// of the global function may not.
import { CookieJar } from "rt:http";
import { AbortSignal } from "rt:web/abort";
import { fetchOver } from "rt:web/fetch";
import { Network } from "rt:web/network";
import { Request, type RequestParts } from "rt:web/request";
import { Response } from "rt:web/response";

const SERVER = "http://127.0.0.1:8080";
const lines: string[] = [];
const local = new Network(true);

function go(path: string, init?: RequestParts): Promise<Response> {
  return fetchOver(local, new Request(`${SERVER}${path}`, init), init);
}

async function show(path: string, init?: RequestParts): Promise<void> {
  const answer = await go(path, init);
  const { status, statusText, redirected, url } = answer;
  lines.push(
    `${status} ${statusText} ${redirected} ${url.replace(SERVER, "")} ${await answer.text()}`,
  );
}

async function failure(asked: Promise<unknown>): Promise<void> {
  try {
    await asked;
    lines.push("no error");
  } catch (error) {
    if (error instanceof Error) {
      const cause = error.cause instanceof Error ? error.cause.code : undefined;
      lines.push(`${error.name} ${error.code} ${cause}`);
    }
  }
}

async function requests(): Promise<void> {
  await show("/a?b=c", { headers: { "X-One": "1" } });
  await show("/a", { method: "POST", body: "héllo" });
  await show("/a", { method: "HEAD" });
  await show("/status/204");
  await show("/to/302?/a", { method: "POST", body: "x" });
  await show("/to/302?/a", { redirect: "manual" });
  lines.push(JSON.stringify(await (await go("/json")).json()));
}

async function cookies(): Promise<void> {
  const jar = new CookieJar();
  await show("/cookies", { jar });
  await show("/x/y", { jar });
  await show("/x/y", { jar, headers: { cookie: "own=1" } });
  await show("/x/y");
}

async function streams(): Promise<void> {
  const { body } = await go("/a");
  const parts: string[] = [];
  if (body !== null) {
    for await (const part of body) {
      parts.push(String.fromCharCode(...part));
    }
  }
  lines.push(parts.join(""));
  await (await go("/a")).body?.cancel();
  await show("/a");
}

async function failures(): Promise<void> {
  await failure(fetch(`${SERVER}/a`));
  await failure(fetchOver(local, "http://127.0.0.1:1/"));
  await failure(go("/a", { signal: AbortSignal.abort() }));
}

export async function run(): Promise<string> {
  await requests();
  await cookies();
  await streams();
  await failures();
  return lines.map((line) => line.trimEnd()).join("\n");
}
