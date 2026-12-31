// @arg: a.test.ts
// @arg: 0
// @exits: 1
// A test that fails before it closes its server leaves nothing open for the next one.

import { onStop } from "rt:http";
import { expect, test, testServer } from "rt:test";
import { host } from "rt:test/host";
import { type Ctx, routed } from "rt:test/hosted";
import { file, main } from "rt:test/runner";

let stops = 0;

export async function run(): Promise<string> {
  const answer = async (ctx: Ctx): Promise<Response> => ctx.notFound();
  host(() => routed({ hosts: [], tree: [], routes: [] }, answer, (_, __, inner) => inner()));
  onStop(() => {
    stops += 1;
  });
  file("a.test.ts");
  test("fails with its server open", async () => {
    await testServer();
    expect(stops).toBe(7);
  });
  test("opens another one", async () => {
    expect(stops).toBe(1);
    const server = await testServer();
    await server.close();
  });
  test("follows one that closed its own", () => expect(stops).toBe(2));
  await main();
  return "";
}
