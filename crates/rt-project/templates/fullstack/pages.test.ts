import { expect, test, testServer } from "rt:test";

test("the page has the items of the API", async () => {
  const server = await testServer({ database: "memory" });
  const headers = { "content-type": "application/json" };
  const body = JSON.stringify({ name: "tea", units: 2 });
  await server.fetch("/api/items/1", { method: "PUT", headers, body });
  const page = await server.fetch("/");
  expect(page.status).toBe(200);
  const text = await page.text();
  expect(text.includes("<li>tea: 2</li>")).toBe(true);
  expect(text.includes("<rt-island")).toBe(true);
  await server.close();
});
