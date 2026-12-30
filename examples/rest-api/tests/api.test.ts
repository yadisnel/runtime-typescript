import { expect, test, testServer } from "rt:test";

const JSON_TYPE = "application/json";

async function textOf(path: string, init: RequestInit = {}): Promise<string> {
  const server = await testServer();
  const response = await server.fetch(path, init);
  await server.close();
  return `${response.status} ${await response.text()}`;
}

test("GET /books gives those of the filters", async () => {
  const kindred = { id: 2, title: "Kindred", author: "octavia-e-butler", year: 1979 };
  expect(await textOf("/books?from=1975")).toBe(`200 ${JSON.stringify([kindred])}`);
});

test("GET /books/:id gives a book, or says that there is none", async () => {
  const server = await testServer();
  const found = await server.fetch("/books/1");
  expect(found.status).toBe(200);
  expect(found.headers.get("content-type")).toBe(JSON_TYPE);
  expect(found.headers.get("x-api-version")).toBe("1");
  const missing = await server.fetch("/books/9");
  expect(missing.status).toBe(404);
  expect(await missing.text()).toBe(
    '{"type":"about:blank","title":"Not Found","status":404,"detail":"There is no book 9"}',
  );
  await server.close();
});

test("POST /books/check gives the new book its number", async () => {
  const body = JSON.stringify({ title: "Dawn", author: "octavia-e-butler", year: 1987 });
  const init = { method: "POST", headers: { "content-type": JSON_TYPE }, body };
  expect(await textOf("/books/check", init)).toBe(
    '200 {"id":4,"title":"Dawn","author":"octavia-e-butler","year":1987}',
  );
  expect((await textOf("/books/check", { ...init, body: "{}" })).startsWith("400 ")).toBe(true);
});

test("GET /authors/:author/books is for readers", async () => {
  const path = "/authors/octavia-e-butler/books";
  expect(await textOf(path)).toBe("401 Say who you are in the header x-reader");
  const read = await textOf(path, { headers: { "x-reader": "ana" } });
  expect(read.startsWith('200 {"reader":"ana","books":[{"id":2,')).toBe(true);
});
