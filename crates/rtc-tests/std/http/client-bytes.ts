// The body of an answer to `httpClient` is its bytes, also those that are no text (034 FR-001).
import { HashMap } from "rt:collections";
import { httpClient } from "rt:http";
import { mockFetch } from "rt:test";

export async function run(): Promise<string> {
  const servers = mockFetch(
    new HashMap([
      ["https://a.example/bytes", () => new Response(new Uint8Array([0, 255, 128, 10]))],
      ["https://a.example/text", () => new Response("ñandú")],
    ]),
  );
  const client = httpClient();
  const bytes = await (await client.get("https://a.example/bytes")).bytes();
  const text = await (await client.get("https://a.example/text")).text();
  servers.restore();
  return `${bytes.join()} ${text}`;
}
