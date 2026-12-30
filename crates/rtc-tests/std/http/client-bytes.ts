// The body of an answer to `httpClient` is its bytes, also those that are no text (034 FR-001).
import { httpClient } from "rt:http";
import { replaceServers } from "rt:http/client/replaced";

export async function run(): Promise<string> {
  replaceServers(async () => new Response(new Uint8Array([0, 255, 128, 10])));
  const client = httpClient();
  const bytes = await (await client.get("https://a.example/")).bytes();
  replaceServers(async () => new Response("ñandú"));
  const text = await (await client.get("https://a.example/")).text();
  replaceServers(null);
  return `${bytes.join()} ${text}`;
}
