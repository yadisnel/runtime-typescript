// @http
// @setting: http.client.allow=10.0.0.0/8,127.0.0.0/8
// @setting: http.client.deny=127.0.0.2/32
// What `[http.client]` of `rt.toml` says is for `fetch` and for the clients without a policy (034 FR-009).
import { type ClientOptions, httpClient, strictPolicy } from "rt:http";

const SERVER = "http://127.0.0.1:8080";
const DENIED = "http://127.0.0.2:8080";

async function told(asked: Promise<Response>): Promise<string> {
  try {
    return String((await asked).status);
  } catch (error) {
    if (!(error instanceof Error)) {
      return "another error";
    }
    const cause = error.cause;
    return String(error.code ?? (cause instanceof Error ? cause.code : undefined));
  }
}

function get(url: string, options: ClientOptions = {}): Promise<Response> {
  return httpClient({ proxy: null, ...options }).get(`${url}/a`);
}

export async function run(): Promise<string> {
  const own = { ...strictPolicy(), strict: false };
  const lines = [
    `fetch ${await told(fetch(`${SERVER}/a`))} ${await told(fetch(`${DENIED}/a`))}`,
    `client ${await told(get(SERVER))} ${await told(get(DENIED))}`,
    `another block ${await told(get("http://192.168.0.1:8080"))}`,
    `denied to all ${await told(get(DENIED, { allowPrivate: true }))}`,
    `own policy ${await told(get(SERVER, { policy: own }))} ${await told(get(SERVER, { policy: strictPolicy() }))}`,
  ];
  return lines.join("\n");
}
