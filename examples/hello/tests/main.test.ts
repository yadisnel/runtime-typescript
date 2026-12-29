import { expect, test } from "rt:test";

import app from "../src/main.ts";

async function read(path: string): Promise<string> {
  const response = await app.fetch(new Request(`http://localhost${path}`));
  return `${response.status} ${await response.text()}`;
}

test("each address has its answer", async () => {
  expect(await read("/")).toBe("200 Hello, world!");
  expect(await read("/json")).toBe("200 {\"message\":\"Hello, world!\"}");
  expect(await read("/other")).toBe("404 Not found");
});
