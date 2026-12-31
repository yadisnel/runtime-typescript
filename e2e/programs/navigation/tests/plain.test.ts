// The links in a browser that runs no scripts, where each one is an `a` that opens a whole page.
import { test, testServer } from "rt:test";
import { browser } from "rt:test/browser";
import { Duration } from "rt:time";

const TIMEOUT = { timeout: Duration.seconds(60) };

for (const engine of ["chromium", "firefox"] as const) {
  test(
    `${engine}: a link opens its page without scripts`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine, javaScript: false })).page();
      await page.goto("/");
      const link = page.getByRole("link", { name: "red" });
      await link.expect().toHaveAttribute("href", "/teams/red");
      await link.click();
      await page.getByRole("heading", { name: "team red" }).expect().toBeVisible();
      await page.getByRole("link", { name: "task" }).click();
      await page.getByRole("heading", { name: "task 7 of red" }).expect().toBeVisible();
      await page.getByRole("link", { name: "lost" }).click();
      await page.getByRole("heading", { name: "missing 404" }).expect().toBeVisible();
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: a link that another page intercepts opens the whole one without scripts`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine, javaScript: false })).page();
      await page.goto("/feed");
      await page.getByRole("link", { name: "one" }).click();
      await page.getByRole("heading", { name: "photo 1" }).expect().toBeVisible();
      await page.getByRole("heading").expect().toHaveCount(1);
      await server.close();
    },
    TIMEOUT,
  );
}
