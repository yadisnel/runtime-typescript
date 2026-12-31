// The check on two small sites: one that is right, and one with a sitemap and a page that are not.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { test } from "node:test";

import { addressesOf, check, wrongInPage, wrongInSitemap } from "./check.mjs";

const schema = await readFile(process.env.SITEMAP_XSD, "utf8");
const SPACE = "http://www.sitemaps.org/schemas/sitemap/0.9";

function sitemap(entries) {
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="${SPACE}">${entries}</urlset>\n`;
}

function page(head) {
  const body = "<h1>Shapes</h1><a href=\"/\">All the shapes</a>";
  return `<!DOCTYPE html><html lang="en"><head>${head}</head><body>${body}</body></html>`;
}

/** Runs `use` with the origin of a server that gives what `answers` has for each path. */
async function served(answers, use) {
  const server = createServer((request, response) => {
    const body = answers(`http://${request.headers.host}`)[request.url];
    const type = request.url.endsWith(".xml") ? "application/xml" : "text/html; charset=utf-8";
    response.writeHead(body === undefined ? 404 : 200, { "content-type": type }).end(body);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  try {
    return await use(`http://127.0.0.1:${server.address().port}`);
  } finally {
    server.closeAllConnections();
    server.close();
  }
}

const COMPLETE = "<title>Shapes</title><meta name=\"description\" content=\"All the shapes that there are.\">";

test("a sitemap is valid or says where it is not", async () => {
  const entry = "<url><loc>http://localhost/</loc><lastmod>2026-12-31</lastmod><priority>0.5</priority></url>";
  assert.deepEqual(await wrongInSitemap(sitemap(entry), schema), []);
  const [line] = await wrongInSitemap(sitemap(entry.replace("0.5", "1.5")), schema);
  assert.match(line, /priority/);
  assert.notDeepEqual(await wrongInSitemap(sitemap(""), schema), []);
});

test("the addresses are those of the sitemap", () => {
  const text = sitemap("<url><loc>http://a/?x=1&amp;y=2</loc></url><url><loc>http://a/b</loc></url>");
  assert.deepEqual(addressesOf(text), ["http://a/?x=1&y=2", "http://a/b"]);
});

test("a page that does not load is wrong", () => {
  assert.deepEqual(wrongInPage({ runtimeError: { message: "no page" }, categories: {}, audits: {} }), ["no page"]);
});

test("a site without a sitemap is wrong", async () => {
  assert.deepEqual(await served(() => ({}), (origin) => check(origin, schema, () => {})), ["/sitemap.xml: 404"]);
});

test("a site that is right has nothing wrong", async () => {
  const answers = (origin) => ({ "/": page(COMPLETE), "/sitemap.xml": sitemap(`<url><loc>${origin}/</loc></url>`) });
  const said = [];
  assert.deepEqual(await served(answers, (origin) => check(origin, schema, (line) => said.push(line))), []);
  assert.equal(said.length, 2);
  assert.match(said[1], /: 100$/);
});

test("a page without a description and with an order not to index it is wrong", async () => {
  const head = "<title>Shapes</title><meta name=\"robots\" content=\"noindex\">";
  const answers = (origin) => ({ "/": page(head), "/sitemap.xml": sitemap(`<url><loc>${origin}/</loc></url>`) });
  const wrong = await served(answers, (origin) => check(origin, schema, () => {}));
  assert.ok(wrong.some((line) => line.includes("meta-description:")), wrong.join("\n"));
  assert.ok(wrong.some((line) => line.includes("is-crawlable:")), wrong.join("\n"));
});
