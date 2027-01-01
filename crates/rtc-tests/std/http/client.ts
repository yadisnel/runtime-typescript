// @http
// The client of `rt:http`, against the server of the test.
import { type ClientOptions, CookieJar, type HttpClient, httpClient, HttpClientError, strictPolicy } from "rt:http";
import { NetError } from "rt:net";
import { HashMap } from "rt:collections";
import { Duration } from "rt:time";

const SERVER = "http://127.0.0.1:8080";
const lines: string[] = [];

function local(options: ClientOptions = {}): HttpClient {
  return httpClient({ allowPrivate: true, proxy: null, baseUrl: `${SERVER}/base/`, ...options });
}

/** A URL without the port of the server, which changes. */
function shown(text: string): string {
  return text.replaceAll(SERVER, "server");
}

async function show(name: string, asked: Promise<Response>): Promise<void> {
  const answer = await asked;
  const { status, statusText, redirected, url } = answer;
  lines.push(`${name}: ${status} ${statusText} ${redirected} ${shown(url)} ${await answer.text()}`);
}

async function failure(name: string, asked: Promise<Response>): Promise<void> {
  try {
    await asked;
    lines.push(`${name}: no error`);
  } catch (error) {
    const code = error instanceof NetError ? error.code : error instanceof TypeError ? "TypeError" : "another error";
    lines.push(`${name}: ${code}`);
  }
}

async function requests(): Promise<void> {
  const client = local({ headers: { "X-One": "1", "X-Two": "2" } });
  await show("get", client.get("a?b=c"));
  await show("own headers", client.get("/a", { headers: { "x-two": "own" } }));
  await show("text", client.post("a", { body: "héllo" }));
  await show("form", client.post("a", { body: new URLSearchParams([["a", "1 2"]]) }));
  await show("bytes", client.put("a", { body: new Uint8Array([104, 105]) }));
  await show("json", client.patch("a", { json: { a: [1, null] } }));
  await show("query", client.delete("a?x=1", { query: new URLSearchParams([["y", "2"]]) }));
  const query = new HashMap<string, string | i64 | boolean>();
  query.set("ok", true);
  await show("map", client.get("a", { query }));
  await show("head", client.head("a"));
  await show("status", client.get("/status/404"));
  lines.push(`${JSON.stringify(await (await client.get("/json")).json())}`);
  await failure("get with a body", client.request("GET", "a", { body: "x" }));
  await failure("a method", client.request("TRACE", "a"));
  const { open, idle, requests: count, reused } = client.stats();
  lines.push(`${open} ${idle} ${count} ${reused}`);
  await client.close();
  lines.push(`${client.stats().open}`);
}

interface Answer {
  a: i32[];
}

/** The kind of an error and what it says. */
async function wrong(name: string, asked: Promise<unknown>): Promise<void> {
  try {
    await asked;
    lines.push(`${name}: no error`);
  } catch (error) {
    if (error instanceof HttpClientError) {
      lines.push(`${name}: ${error.status} ${shown(error.url)} [${error.body}]`);
      return;
    }
    lines.push(`${name}: ${error instanceof Error ? error.name : "another error"}`);
  }
}

async function values(): Promise<void> {
  const client = local();
  const got = await client.getJson<Answer>("/json");
  lines.push(`a value: ${JSON.stringify(got)}`);
  const posted = await client.postJson<string[], Answer>("/json", ["x"]);
  lines.push(`after a post: ${posted.a.length}`);
  await wrong("another type", client.getJson<{ missing: string }>("/json"));
  await wrong("no json", client.getJson<Answer>("/a"));
  await wrong("no success", client.getJson<Answer>("/status/404"));
  await wrong("what a post sends", client.postJson<string[], Answer>("/refuses", ["x"]));
}

async function redirects(): Promise<void> {
  const client = local({ headers: { authorization: "secret" } });
  for (const status of [301, 302, 303, 307, 308]) {
    await show(`post ${status}`, client.post(`/to/${status}?/a`, { body: "x" }));
  }
  await show("put 303", client.put("/to/303?/a", { body: "x" }));
  await show("put 301", client.put("/to/301?/a", { body: "x" }));
  await show("head 303", client.head("/to/303?/a"));
  const other = SERVER.replace("127.0.0.1", "localhost");
  const answer = await client.get(`/to/302?${other}/a`);
  lines.push(`another origin: ${await answer.text()}`);
  const named = local({ headers: { host: "other.test" } });
  await show("a host", named.get("/to/302?/a"));
  const left = await named.get(`/to/302?${other}/a`);
  lines.push(`a host and another origin: ${await left.text()}`);
  await failure("too many", client.get("/to/302?/to/302"));
  await show("none", local({ followRedirects: 0 }).get("/to/302?/a"));
  await failure("another scheme", client.get("/to/302?ftp://a/"));
  await failure("no url", client.get("/to/302?http://["));
  await failure("a scheme", client.get("ftp://127.0.0.1/"));
  await show("a length", client.post("/to/303?/a", { body: "x", headers: { "content-length": "1" } }));
  const unwanted = local({ timeout: Duration.seconds(5) });
  await show("a long redirect", unwanted.get("/flood?/a"));
  lines.push(`reused: ${unwanted.stats().reused}`);
  await failure("a long one to another scheme", unwanted.get("/flood?ftp://a/"));
  lines.push(`left: ${unwanted.stats().open - unwanted.stats().idle}`);
}

async function retries(): Promise<void> {
  const retry = { base: Duration.millis(1) };
  await show("busy", local({ retry: { ...retry, attempts: 2 } }).get("/busy"));
  await show("free", local({ retry }).get("/busy"));
  await show("always busy", local({ retry }).get("/status/503"));
  await show("post", local({ retry }).post("/status/503"));
  await failure("refused", local({ retry }).get("http://127.0.0.1:1/"));
}

async function cookies(): Promise<void> {
  const jar = new CookieJar();
  const client = local({ jar });
  await show("sets", client.get("/cookies"));
  await show("sends", client.get("/a"));
  await show("sends by path", client.get("/x/y"));
  await show("own", client.get("/a", { headers: { cookie: "c=3" } }));
}

async function ending(name: string, asked: Promise<Response>): Promise<void> {
  try {
    await asked;
    lines.push(`${name}: no error`);
  } catch (error) {
    lines.push(`${name}: ${error instanceof Error ? `${error.name} ${error.message}` : "another error"}`);
  }
}

async function signals(): Promise<void> {
  const client = local({ retry: { base: Duration.minutes(5), max: Duration.minutes(5), jitter: false } });
  await ending("aborted before", client.get("a", { signal: AbortSignal.abort(new Error("no more")) }));
  const controller = new AbortController();
  const asked = client.get("/status/503", { signal: controller.signal, timeout: Duration.hours(1) });
  setTimeout(() => controller.abort(), 5);
  await ending("aborted between attempts", asked);
  await ending("over", client.get("/status/503", { signal: AbortSignal.timeout(5), timeout: Duration.hours(1) }));
  await show("not aborted", client.get("/a", { signal: new AbortController().signal }));
}

async function policies(): Promise<void> {
  await failure("private", httpClient({ proxy: null }).get(`${SERVER}/a`));
  await failure("strict", httpClient({ proxy: null, policy: strictPolicy() }).get("http://example.com/"));
  const policy = { ...strictPolicy(), strict: false, allow: ["127.0.0.0/8"] };
  await show("allowed", httpClient({ proxy: null, policy }).get(`${SERVER}/a`));
  await failure("denied", local({ policy: { ...policy, deny: ["127.0.0.1/32"] } }).get("a"));
}

export async function run(): Promise<string> {
  await requests();
  await values();
  await redirects();
  await retries();
  await cookies();
  await signals();
  await policies();
  return lines.join("\n");
}
