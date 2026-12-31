// The files of the program, which a test and its browsers get as those of the server.
import { expect, test, testServer } from "rt:test";
import { browser } from "rt:test/browser";
import { Duration } from "rt:time";

const TIMEOUT = { timeout: Duration.seconds(60) };
const IMMUTABLE = "public, max-age=31536000, immutable";

/** The address in `page` of the file whose name has this end. */
function addressIn(page: string, end: string): string {
  const addresses = page.split('"').filter((part) => part.startsWith("/_a/"));
  return addresses.find((address) => address.endsWith(end)) ?? "";
}

test("a test gets the files with the rules of the server", async () => {
  const server = await testServer();
  const page = await (await server.fetch("/")).text();
  const sheet = addressIn(page, ".css");
  const found = await server.fetch(sheet);
  expect([found.status, found.headers.get("cache-control")]).toEqual([200, IMMUTABLE]);
  expect((await found.text()).includes(".seen")).toBe(true);
  const known = { "if-none-match": found.headers.get("etag") ?? "" };
  expect((await server.fetch(sheet, { headers: known })).status).toBe(304);
  expect((await server.fetch(sheet, { method: "POST" })).status).toBe(405);
  expect((await server.fetch("/_a/none.css")).status).toBe(404);

  const terms = addressIn(page, ".txt");
  const whole = await (await server.fetch(terms)).text();
  expect(whole.startsWith("1. A line") && whole.endsWith("length.\n")).toBe(true);
  const part = await server.fetch(terms, { headers: { range: "bytes=3-8" } });
  expect([part.status, await part.text()]).toEqual([206, "A line"]);
  const small = await server.fetch(terms, { headers: { "accept-encoding": "br, gzip" } });
  expect(small.headers.get("content-encoding")).toBe("br");
  expect((await small.bytes()).length).toBeLessThan(whole.length);
  await server.close();
});

for (const engine of ["chromium", "firefox"] as const) {
  test(
    `${engine}: an island counts clicks, with the whole style sheet`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      await page.goto("/");
      const heading = page.getByRole("heading", { name: "Counted" });
      await heading.expect().toHaveCount(0);
      for (let clicks = 1; clicks < 3; clicks += 1) {
        await page.getByRole("button", { name: "Count" }).click();
        await page.getByRole("status").expect().toHaveText(`${clicks} clicks`);
      }
      await heading.expect().toBeVisible();
      await server.close();
    },
    TIMEOUT,
  );
}
