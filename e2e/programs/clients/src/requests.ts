// Requests through a proxy, over HTTP/2, to places that the policy refuses, and of a program that leaves.
import { env } from "rt:config";
import { type ClientOptions, type HttpClient, httpClient, type OutboundPolicy } from "rt:http";
import { NetError } from "rt:net";
import { Duration } from "rt:time";

/** How many requests go at once. */
const TOGETHER = 5;
/** A request that the policy lets by finds a server that answers, so this only ends a test that fails. */
const TIMEOUT = Duration.seconds(5);

/** What a request gives: its status and its body, or the code of its error. */
async function told(asked: Promise<Response>): Promise<string> {
  try {
    const answer = await asked;
    return `${answer.status} ${await answer.text()}`;
  } catch (error) {
    if (!(error instanceof Error)) {
      return "another error";
    }
    const { cause } = error;
    return String((cause instanceof Error ? cause.code : undefined) ?? error.code ?? error.name);
  }
}

function client(options: ClientOptions): HttpClient {
  return httpClient({ timeout: TIMEOUT, retry: { attempts: 1 }, ...options });
}

/** Plain HTTP through a proxy that the options or the environment name. */
export async function proxies(): Promise<void> {
  const named = client({ proxy: env.require("PROXY") });
  console.log(`named: ${await told(named.get("http://a.test/a?b=c"))}`);
  console.log(`an address: ${await told(named.get("http://10.0.0.1/"))}`);
  console.log(`environment: ${await told(client({}).get("http://a.test/env"))}`);
  console.log(`fetch: ${await told(fetch("http://a.test/fetch"))}`);
  const own = env.require("OWN");
  console.log(`not through it: ${await told(client({ allowPrivate: true }).get(`${own}/direct`))}`);
  console.log(
    `none: ${await told(client({ proxy: null, allowPrivate: true }).get(`${own}/none`))}`,
  );
}

/** Asks several times at once on a client that has a connection, and says how many connections it has then. */
async function together(name: string, asks: HttpClient): Promise<void> {
  console.log(`${name}: ${await told(asks.get("https://secure.test/first"))}`);
  const numbers = Array.from({ length: TOGETHER }, (_, at) => at);
  const answers = await Promise.all(
    numbers.map((at) => told(asks.get(`https://secure.test/${at}`))),
  );
  console.log(answers.join("\n"));
  const { open, requests } = asks.stats();
  console.log(
    `${name}: ${requests} requests, ${open === 1 ? "one connection" : "several connections"}`,
  );
  await asks.close();
}

/** HTTPS through the tunnel of a proxy, up to a server of rt. */
export async function tunnels(): Promise<void> {
  const proxy = env.require("PROXY");
  const tls = { ca: env.require("CA") };
  const secret = client({ proxy, tls });
  await together("http2", secret);
  await together("http1", client({ proxy, tls, http2: false }));
  const large = "x".repeat(1_000_000);
  const posted = await client({ proxy, tls }).post("https://secure.test/post", { body: large });
  console.log(`posted: ${posted.status} ${(await posted.text()) === large}`);
  console.log(`unknown authority: ${await told(client({ proxy }).get("https://secure.test/"))}`);
  console.log(`another name: ${await told(client({ proxy, tls }).get("https://other.test/"))}`);
  const stranger = client({ proxy: env.require("STRANGER"), tls });
  console.log(`no password: ${await told(stranger.get("https://secure.test/"))}`);
}

/** What no request may reach, named by its address, by a name and by the redirect of a server that is right. */
export async function policies(): Promise<void> {
  const [open, port, name] = [env.require("OPEN"), env.require("HIDDEN"), env.require("NAME")];
  const closed = client({ proxy: null });
  const policy: OutboundPolicy = {
    allowPrivate: false,
    allow: ["127.0.0.1/32"],
    deny: [],
    strict: false,
  };
  const some = client({ proxy: null, policy });
  for (const host of ["127.0.0.1", "localhost", name]) {
    console.log(`closed: ${await told(closed.get(`http://${host}:${port}/closed`))}`);
    console.log(`fetch: ${await told(fetch(`http://${host}:${port}/fetch`))}`);
  }
  console.log(`allowed: ${await told(some.get(`${open}/here`))}`);
  for (const host of ["127.0.0.2", name]) {
    console.log(`direct: ${await told(some.get(`http://${host}:${port}/direct`))}`);
    for (const status of [301, 302, 303, 307, 308]) {
      const url = `${open}/to/${status}?http://${host}:${port}/redirected`;
      console.log(`redirect ${status}: ${await told(some.get(url))}`);
    }
  }
  const denied = client({
    proxy: null,
    policy: { allowPrivate: true, allow: [], deny: ["0.0.0.0/0", "::/0"], strict: false },
  });
  console.log(`denied: ${await told(denied.get(`http://${name}:${port}/denied`))}`);
  // The name and the port do work: only the policy kept the others out.
  const all = client({ proxy: null, allowPrivate: true });
  console.log(`control: ${await told(all.get(`${open}/to/302?http://${name}:${port}/control`))}`);
}

/** Leaves a request that has no answer, and one whose body is half read. */
export async function leaves(): Promise<void> {
  const server = env.require("SERVER");
  const asks = client({ proxy: null, allowPrivate: true });
  const reason = new NetError("enough", "ECANCELED", "read");
  const [waiting, reading] = [new AbortController(), new AbortController()];
  setTimeout(() => waiting.abort(reason), 100);
  console.log(`no answer: ${await told(asks.get(`${server}/silent`, { signal: waiting.signal }))}`);
  const { status, body } = await asks.get(`${server}/half`, { signal: reading.signal });
  const reader = body?.getReader();
  const first = await reader?.read();
  console.log(`half: ${status} ${new TextDecoder().decode(first?.value)}`);
  reading.abort(reason);
  try {
    await reader?.read();
    console.log("the body goes on");
  } catch (error) {
    console.log(`half: ${error === reason}`);
  }
  // The server answers when it has seen both connections end.
  console.log(`then: ${await told(asks.get(`${server}/ended`))} ${asks.stats().open}`);
}
