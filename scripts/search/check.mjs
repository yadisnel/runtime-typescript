// What a search engine finds in a site: each page of its sitemap has 100 in the SEO audits of Lighthouse, and the
// sitemap is valid against the schema of sitemaps.org.
//
//   node check.mjs <origin> <sitemap.xsd>
//
// It prints a line for each page and for each thing that is wrong. Exit status: 0 when nothing is, or 1.

import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";

import { launch } from "chrome-launcher";
import lighthouse from "lighthouse";
import { validateXML } from "xmllint-wasm";

export const WHOLE = 100;
// The tests run as root in a container, where the sandbox of Chromium does not start.
export const FLAGS = ["--headless=new", "--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage"];

/** What is wrong with the text of a sitemap, by the schema. */
export async function wrongInSitemap(text, schema) {
  const { valid, errors } = await validateXML({ xml: [{ fileName: "sitemap.xml", contents: text }], schema: [schema] });
  return valid ? [] : errors.map(({ rawMessage }) => rawMessage);
}

/** The addresses of a sitemap. */
export function addressesOf(text) {
  return [...text.matchAll(/<loc>([^<]*)<\/loc>/g)].map(([, address]) => address.replaceAll("&amp;", "&"));
}

/** What is wrong with a page, from the result of Lighthouse. */
export function wrongInPage({ categories, audits, runtimeError }) {
  if (runtimeError !== undefined) {
    return [runtimeError.message];
  }
  const { score, auditRefs } = categories.seo;
  if (score !== null && score * WHOLE === WHOLE) {
    return [];
  }
  const failed = auditRefs.map(({ id }) => audits[id]).filter((audit) => audit.score !== null && audit.score < 1);
  return [`${Math.round((score ?? 0) * WHOLE)} of ${WHOLE}`, ...failed.map(({ id, title }) => `${id}: ${title}`)];
}

/** Looks at the site of `origin` and gives a line for each thing that is wrong. */
export async function check(origin, schema, say) {
  const answer = await fetch(new URL("/sitemap.xml", origin));
  if (!answer.ok) {
    return [`/sitemap.xml: ${answer.status}`];
  }
  const text = await answer.text();
  const wrong = (await wrongInSitemap(text, schema)).map((line) => `/sitemap.xml: ${line}`);
  const addresses = addressesOf(text);
  if (addresses.length === 0) {
    return [...wrong, "/sitemap.xml: no page"];
  }
  say(`/sitemap.xml: ${addresses.length} pages`);
  const browser = await launch({ chromePath: process.env.CHROME_PATH, chromeFlags: FLAGS, logLevel: "error" });
  try {
    for (const address of addresses) {
      const found = await lighthouse(address, { port: browser.port, onlyCategories: ["seo"], logLevel: "error" });
      const lines = wrongInPage(found.lhr);
      wrong.push(...lines.map((line) => `${address}: ${line}`));
      say(`${address}: ${lines.length === 0 ? WHOLE : lines[0]}`);
    }
  } finally {
    await browser.kill();
  }
  return wrong;
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [origin, schema] = process.argv.slice(2);
  if (schema === undefined) {
    console.error("usage: node check.mjs <origin> <sitemap.xsd>");
    process.exit(2);
  }
  const wrong = await check(origin, await readFile(schema, "utf8"), console.log);
  wrong.forEach((line) => console.error(`wrong: ${line}`));
  process.exitCode = wrong.length === 0 ? 0 : 1;
}
