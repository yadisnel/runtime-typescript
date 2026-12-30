// Calls a route of the application of the project for `rt_run_route` of `rt mcp` (064 FR-007): the program that
// `crates/rt-cli/src/cmd/test/route.rs` writes has this module and that of the application.
// @internal

import { args } from "../cli/process.ts";
import { json } from "../json/mod.ts";
import { record } from "./report.ts";
import { testServer } from "./server.ts";

/** The request, in the first argument of the process. */
interface Asked {
  readonly method: string;
  readonly path: string;
  readonly body: string | null;
  readonly headers: [name: string, value: string][];
}

/** Sends the request and tells the answer as a record of the report. */
export async function main(): Promise<void> {
  const [text = "{}"] = args();
  const { method, path, body, headers } = json.parse<Asked>(text);
  const server = await testServer();
  const response = await server.fetch(path, { method, body, headers: new Headers(headers) });
  const names: [string, string][] = [...response.headers];
  record("answer", [
    ["status", String(response.status)],
    [
      "headers",
      `{${names.map(([name, value]) => `${JSON.stringify(name)}:${JSON.stringify(value)}`).join(",")}}`,
    ],
    ["body", JSON.stringify(await response.text())],
  ]);
  await server.close();
}
