import { expect, test, testServer } from "rt:test";

const ITEM = "/api/items/1";

function put(name: string, units: i32): RequestInit {
  const headers = { "content-type": "application/json" };
  return { method: "PUT", headers, body: JSON.stringify({ name, units }) };
}

test("keeps an item, changes it and deletes it", async () => {
  const server = await testServer({ database: "memory" });
  expect((await server.fetch(ITEM)).status).toBe(404);
  expect((await server.fetch(ITEM, put("tea", 2))).status).toBe(200);
  await server.fetch(ITEM, put("tea", 1));
  const kept = await server.fetch(ITEM);
  expect(await kept.json()).toEqual({ id: 1, name: "tea", units: 1 });
  expect(kept.headers.get("cache-control")).toBe("no-store");
  expect((await server.fetch(ITEM, { method: "DELETE" })).status).toBe(204);
  expect((await server.fetch(ITEM, { method: "DELETE" })).status).toBe(404);
  await server.close();
});

test("refuses an item without a name", async () => {
  const server = await testServer({ database: "memory" });
  expect((await server.fetch(ITEM, put("", 2))).status).toBe(400);
  expect((await server.fetch(ITEM)).status).toBe(404);
  await server.close();
});

test("says that it is well", async () => {
  const server = await testServer({ database: "memory" });
  expect(await (await server.fetch("/api/health")).json()).toEqual({ ok: true });
  await server.close();
});
