// A test that fails, so that what is saved of its page can be looked at.

import { test, testServer } from "rt:test";
import { browser } from "rt:test/browser";

test("waits for nothing", async () => {
  const server = await testServer();
  const page = await (await browser()).page();
  await page.goto("/");
  await page.getByText("Nowhere").click();
  await server.close();
});
