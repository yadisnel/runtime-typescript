// Where the project lets the requests of `fetch` and of the clients of `rt:http` go: `[http.client]` of `rt.toml` (034 FR-009).
import { programSetting } from "./native.ts";

function blocksOf(key: string): string[] {
  const written = programSetting(key);
  return written === "" ? [] : written.split(",");
}

/** The blocks of addresses that are right though they are private. */
export function allowedBlocks(): string[] {
  return blocksOf("http.client.allow");
}

/** The blocks of addresses that are never right, whatever the options of a client say. */
export function deniedBlocks(): string[] {
  return blocksOf("http.client.deny");
}
