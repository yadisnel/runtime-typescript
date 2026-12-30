// The `fetch` of the global scope (021 FR-002).
import { fetchOver } from "./fetch.ts";
import { network } from "./network.ts";
import { replaced } from "./replaced.ts";
import type { Request, RequestParts } from "./request.ts";
import type { Response } from "./response.ts";
import type { URL } from "./url.ts";

export function fetch(input: string | URL | Request, init?: RequestParts): Promise<Response> {
  return fetchOver(replaced.transport ?? network, input, init);
}
