// The rules of `rt.toml` in the tests of a program: its base path, its redirects, its rewrites and the end of its paths.
import { expect, test, testServer } from "rt:test";
import { browser } from "rt:test/browser";
import { Duration } from "rt:time";

const TIMEOUT = { timeout: Duration.seconds(60) };

test("the rules of the project go before its routes", async () => {
  const server = await testServer();
  const asked = async (path: string): Promise<string> => {
    const { status, headers } = await server.fetch(path);
    return `${status} ${headers.get("location") ?? ""}`;
  };
  expect(await asked("/shop")).toBe("200 ");
  expect(await asked("/shop/start")).toBe("200 ");
  expect(await asked("/shop/old/1?x=2")).toBe("308 /shop/new/1?x=2");
  expect(await asked("/shop/start/")).toBe("308 /shop/start");
  expect(await asked("/start")).toBe("404 ");
  const said = await server.fetch("/shop/say/hi?x=1", { method: "POST", body: "there" });
  expect(await said.text()).toBe("/echo?word=hi&x=1 there");
  await server.close();
});

test("a rewrite sends a request to another server", async () => {
  const server = await testServer();
  const answer = await server.fetch("/shop/else/a@b?x=1", { method: "POST", body: "hi", redirect: "manual" });
  expect(`${answer.status} ${answer.headers.get("location") ?? ""}`).toBe("302 /away");
  const got = await answer.text();
  expect(got.startsWith("post /in/a%40b?x=1 http/1.1")).toBe(true);
  expect(got.includes("x-forwarded-host: localhost")).toBe(true);
  expect(got.endsWith("hi")).toBe(true);
  // A URL takes out a segment that is two dots, and not one that has more.
  expect((await server.fetch("/shop/else/..%2fx")).status).toBe(400);
  await server.close();
});

for (const engine of ["chromium", "firefox"] as const) {
  test(
    `${engine}: a page under the base path has its island`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      await page.goto("/shop/start");
      await page.getByRole("button", { name: "Count" }).click();
      await page.getByRole("status").expect().toHaveText("1 clicks");
      await server.close();
    },
    TIMEOUT,
  );
}
