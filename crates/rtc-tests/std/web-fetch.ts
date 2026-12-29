// What `fetch` does with redirects, `data:` URLs and signals (021 FR-002). The transport is a table of answers.
import { AbortController, AbortSignal } from "rt:web/abort";
import { fetchOver, type Incoming, type Outgoing } from "rt:web/fetch";
import { Request, type RequestParts } from "rt:web/request";
import { Response } from "rt:web/response";
import { URL } from "rt:web/url";

const lines: string[] = [];
const out = (...values: readonly unknown[]): void => {
  lines.push(values.map(String).join(" "));
};

async function failure(run: () => Promise<unknown>): Promise<string> {
  try {
    await run();
  } catch (error) {
    if (error instanceof Error) {
      return error.name;
    }
  }
  return "no error";
}

/** Says what arrives and answers `/<status>?to=<location>` with a redirect, and the rest with its body. */
const transport = {
  async send({ method, url, headers, body }: Outgoing): Promise<Incoming> {
    const names = ["accept", "authorization", "content-type", "cookie", "x-own"];
    const given = names.map((name) => `${name}=${headers.get(name) ?? "-"}`);
    out(" ", method, url.href.slice(0, url.href.length - url.hash.length), ...given, await body.text());
    const status = Number(url.pathname.slice(1));
    const to = url.searchParams.get("to");
    const answer = new Response(status === 0 ? `path ${url.pathname}` : "moved", {
      status: status === 0 ? 200 : status,
      headers: to === null ? {} : { location: to },
    });
    return { status: answer.status, statusText: "", headers: answer.headers, body: method === "HEAD" ? null : answer.body };
  },
};

const go = (input: string | URL | Request, init?: RequestParts): Promise<Response> => fetchOver(transport, input, init);

async function show(response: Response): Promise<void> {
  out(response.status, response.ok, response.redirected, response.url, response.type, await response.text());
}

const HOST = "http://one.test";
const secret = { authorization: "Basic x", cookie: "a=b", "x-own": "1" };

async function redirects(): Promise<void> {
  await show(await go(`${HOST}/0#part`));
  await show(await go(`${HOST}/302?to=/0`, { headers: secret }));
  await show(await go(`${HOST}/302?to=http://two.test/0`, { headers: secret }));
  for (const status of [301, 302, 303, 307, 308]) {
    await show(await go(`${HOST}/${status}?to=/0`, { method: "POST", body: "text" }));
    await show(await go(`${HOST}/${status}?to=/0`, { method: "PUT", body: "text" }));
  }
  await show(await go(`${HOST}/303?to=/0`, { method: "HEAD" }));
  await show(await go(`${HOST}/302`));
  await show(await go(`${HOST}/302?to=/0`, { redirect: "manual" }));
  out(await failure(() => go(`${HOST}/302?to=/0`, { redirect: "error" })));
  out(await failure(() => go(`${HOST}/302?to=ftp://one.test/`)));
  out(await failure(() => go(`${HOST}/302?to=http://[`)));
}

async function schemes(): Promise<void> {
  for (
    const url of [
      "data:,a%20b%zz%4",
      "data:text/html;charset=utf-8,<p>",
      "data:;charset=x,y#z",
      "data:;base64,aGk=",
      "data:TEXT/Plain ; a=\"b\\\"c\" ;a=2; BASE64,aG k",
      "data:bad,x",
    ]
  ) {
    const response = await go(url);
    out(response.status, response.statusText, response.headers.get("content-type"), response.url, await response.text());
  }
  out(await failure(() => go("data:text/plain")));
  out(await failure(() => go("data:;base64,a")));
  out(await failure(() => go("ftp://one.test/")));
  out(await failure(() => go("/relative")));
}

async function signals(): Promise<void> {
  out(await failure(() => go(HOST, { signal: AbortSignal.abort() })));
  const controller = new AbortController();
  const slow = { send: (): Promise<Incoming> => new Promise<Incoming>(() => {}) };
  const waits = failure(() => fetchOver(slow, HOST, { signal: controller.signal }));
  controller.abort(new RangeError("enough"));
  out(await waits);
  const request = new Request(`${HOST}/0`, { method: "POST", body: "text" });
  await show(await go(request));
  out(request.bodyUsed, await failure(() => go(request)));
}

export async function run(): Promise<string> {
  await redirects();
  await schemes();
  await signals();
  return lines.join("\n");
}
