// @arg: a.test.ts
// @arg: 7
// @exits: 1
// A request without an answer fails its test though the program catches the error, and the routes end with the test (055 FR-004).

import { HashMap } from "rt:collections";
import { httpClient } from "rt:http";
import { expect, mockFetch, test } from "rt:test";
import { file, main } from "rt:test/runner";

type Answer = (req: Request) => Response | Promise<Response>;

const routes = new HashMap<string, Answer>([["https://a.test/*", () => new Response("yes")]]);

function register(): void {
  file("a.test.ts");
  test("catches the error", async () => {
    mockFetch(routes);
    try {
      await httpClient().get("https://b.test/");
    } catch {
      return;
    }
  });
  test("has its own routes", async () => {
    mockFetch(routes);
    expect(await (await httpClient().get("https://a.test/")).text()).toBe("yes");
  });
}

export async function run(): Promise<string> {
  register();
  await main();
  return "";
}
