import { expect, test, testServer } from "rt:test";

import { posted, sent } from "./post.ts";
import { type Page, Visitor } from "./visitor.ts";

const SECRET = "correct horse battery";

async function signedUp(visitor: Visitor, name: string): Promise<Page> {
  return await visitor.send(await visitor.open("/sign-up"), 0, [
    ["name", name],
    ["email", `${name.toLowerCase()}@example.com`],
    ["password", SECRET],
  ]);
}

test("somebody signs up, signs out and signs in", async () => {
  const server = await testServer({ database: "memory", env: posted() });
  const ada = new Visitor(server);
  expect((await signedUp(ada, "Ada")).path).toBe("/tasks");

  const other = new Visitor(server);
  const wrong = await other.send(await other.open("/sign-in"), 0, [
    ["email", "ada@example.com"],
    ["password", "wrong"],
  ]);
  expect(wrong.path).toBe("/sign-in");
  expect(wrong.text.includes("The address or the password is wrong")).toBe(true);
  expect(wrong.text.includes("ada@example.com")).toBe(true);
  expect(wrong.text.includes('wrong"')).toBe(false);
  const unknown = await other.send(wrong, 0, [["email", "eve@example.com"], ["password", SECRET]]);
  expect(unknown.path).toBe("/sign-in");
  expect(unknown.text.includes("The address or the password is wrong")).toBe(true);
  const right = await other.send(unknown, 0, [["email", "ada@example.com"], ["password", SECRET]]);
  expect(right.path).toBe("/tasks");
  // The server closes when its tasks have ended.
  await server.close();
  expect(sent.length).toBe(1);
  expect(sent[0]?.includes("To: ada@example.com")).toBe(true);
});

test("an address has one account, and a password is long", async () => {
  const server = await testServer({ database: "memory", env: posted() });
  await signedUp(new Visitor(server), "Ada");
  const again = await signedUp(new Visitor(server), "Ada");
  expect(again.text.includes("There is an account with this address")).toBe(true);
  const visitor = new Visitor(server);
  const short = await visitor.send(await visitor.open("/sign-up"), 0, [
    ["name", "Grace"],
    ["email", "grace@example.com"],
    ["password", "short"],
  ]);
  expect(short.path).toBe("/sign-up");
  expect(short.text.includes('aria-invalid="true"')).toBe(true);
  await server.close();
});

test("a person adds, changes and deletes a task", async () => {
  const server = await testServer({ database: "memory", env: posted() });
  const ada = new Visitor(server);
  const list = await ada.send(await signedUp(ada, "Ada"), 0, [["title", "Write <the> notes"]]);
  expect(list.text.includes("1 task")).toBe(true);
  expect(list.text.includes("Write &lt;the&gt; notes")).toBe(true);
  // A box does nothing without JavaScript, so the page has none.
  expect(list.text.includes('data-n="tasks"')).toBe(true);
  // The head has the rules of the style sheet, which name the boxes.
  const [, content = ""] = list.text.split("<main>");
  expect(content.includes('type="checkbox"')).toBe(false);

  const path = /\/tasks\/[\w-]+/.exec(list.text)?.[0] ?? "";
  const changed = await ada.send(await ada.open(path), 0, [
    ["title", "Read them"],
    ["done", "true"],
  ]);
  expect(changed.text.includes("Read them")).toBe(true);
  expect(changed.text.includes('class="done"')).toBe(true);

  const grace = new Visitor(server);
  await signedUp(grace, "Grace");
  expect((await grace.open(path)).status).toBe(404);

  const empty = await ada.send(await ada.open(path), 1, []);
  expect(empty.text.includes("Nothing to do")).toBe(true);
  await server.close();
});

test("nobody reads the tasks or the chat without signing in", async () => {
  const server = await testServer({ database: "memory", env: posted() });
  const visitor = new Visitor(server);
  expect((await visitor.open("/tasks")).status).toBe(401);
  expect((await visitor.open("/chat")).status).toBe(401);
  await server.close();
});

test("everybody reads what somebody says", async () => {
  const server = await testServer({ database: "memory", env: posted() });
  const ada = new Visitor(server);
  await signedUp(ada, "Ada");
  await ada.send(await ada.open("/chat"), 0, [["body", "Hello, all"]]);
  const grace = new Visitor(server);
  await signedUp(grace, "Grace");
  const { text } = await grace.open("/chat");
  expect(text.includes("<strong>Ada</strong> Hello, all")).toBe(true);
  expect(text.includes('data-n="conversation"')).toBe(true);
  await server.close();
});

test("the pages are in the language of the visitor", async () => {
  const server = await testServer({ database: "memory", env: posted() });
  const { text } = await new Visitor(server, "es-ES,es;q=0.9").open("/sign-in");
  expect(text.includes('<html lang="es">')).toBe(true);
  expect(text.includes("Contraseña")).toBe(true);
  await server.close();
});

test("a search engine finds the public pages and what each one is", async () => {
  const server = await testServer({ database: "memory", env: posted() });
  const visitor = new Visitor(server, "es");
  const home = await visitor.open("/");
  expect(home.text.includes("<title>Tasks and talk</title>")).toBe(true);
  expect(home.text.includes('name="description" content="Una lista')).toBe(true);
  expect(home.text.includes('/manifest.webmanifest"')).toBe(true);
  const sitemap = await visitor.open("/sitemap.xml");
  expect(sitemap.text.includes("<loc>http://localhost/sign-up</loc>")).toBe(true);
  const robots = await visitor.open("/robots.txt");
  expect(robots.text.includes("Disallow: /tasks")).toBe(true);
  await server.close();
});
