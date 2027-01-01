import { afterAll, beforeAll, expect, test, type TestServer, testServer } from "rt:test";

const JSON_TYPE = "application/json";
const DAWN = { title: "Dawn", author: "octavia-e-butler", year: 1987 };

let server: TestServer;

beforeAll(async () => {
  server = await testServer({ database: "memory" });
});

afterAll(async () => {
  await server.close();
});

async function textOf(path: string, init: RequestInit = {}): Promise<string> {
  const response = await server.fetch(path, init);
  return `${response.status} ${await response.text()}`;
}

function put(body: string): RequestInit {
  return { method: "PUT", headers: { "content-type": JSON_TYPE }, body };
}

async function titles(query: string): Promise<string> {
  const books = await textOf(`/books${query}`);
  return [...books.matchAll(/"title":"([^"]*)"/g)].map(([, title = ""]) => title).join(", ");
}

test("each filter of the books is optional, and two go together", async () => {
  expect(await titles("")).toBe("A Wizard of Earthsea, Kindred, The Dispossessed");
  expect(await titles("?from=1974")).toBe("Kindred, The Dispossessed");
  expect(await titles("?author=ursula-k-le-guin")).toBe("A Wizard of Earthsea, The Dispossessed");
  expect(await titles("?author=ursula-k-le-guin&from=1970")).toBe("The Dispossessed");
  expect(await titles("?author=nobody")).toBe("");
});

test("GET /books/:id gives a book, or says that there is none", async () => {
  const found = await server.fetch("/books/1");
  expect(found.status).toBe(200);
  expect(found.headers.get("content-type")).toBe(JSON_TYPE);
  expect(found.headers.get("x-api-version")).toBe("1");
  const missing = await server.fetch("/books/9");
  expect(missing.status).toBe(404);
  expect(await missing.text()).toBe(
    '{"type":"about:blank","title":"Not Found","status":404,"detail":"There is no book 9"}',
  );
});

test("a book is written, changed and taken away by its number", async () => {
  expect(await textOf("/books/4", put(JSON.stringify(DAWN)))).toBe(
    `201 ${JSON.stringify({ id: 4, ...DAWN })}`,
  );
  const other = { id: 4, ...DAWN, title: "Imago", year: 1989 };
  expect(await textOf("/books/4", put(JSON.stringify(other)))).toBe(`200 ${JSON.stringify(other)}`);
  expect(await textOf("/books/4")).toBe(`200 ${JSON.stringify(other)}`);
  expect(await textOf("/books/4", { method: "DELETE" })).toBe("204 ");
  expect((await textOf("/books/4", { method: "DELETE" })).startsWith("404 ")).toBe(true);
});

test("a book that is not right is refused with what is wrong", async () => {
  const wrong = await textOf("/books/4", put(JSON.stringify({ ...DAWN, title: "", year: 3000 })));
  expect(wrong.startsWith("400 ")).toBe(true);
  expect(wrong).toContain('"pointer":"/title"');
  expect(wrong).toContain('"pointer":"/year"');
  expect((await textOf("/books/4")).startsWith("404 ")).toBe(true);
});

test("GET /authors/:author/books is for readers", async () => {
  const path = "/authors/octavia-e-butler/books";
  expect(await textOf(path)).toBe("401 Say who you are in the header x-reader");
  const read = await textOf(path, { headers: { "x-reader": "ana" } });
  expect(read.startsWith('200 {"reader":"ana","books":[{"id":2,')).toBe(true);
});
