import { readText } from "rt:fs";
import { expect, test, testServer } from "rt:test";
import { browser } from "rt:test/browser";
import { Duration } from "rt:time";

const TIMEOUT = { timeout: Duration.seconds(60) };

const [, ...parts] = (await readText("tests/a11y.txt")).split("\n=== ");

for (const engine of ["chromium", "firefox"] as const) {
  for (const part of parts) {
    const [rule = ""] = part.split("\n");
    test(
      `${engine}: ${rule} tells the page that breaks it and not the one that is mended`,
      async () => {
        const server = await testServer();
        const page = await (await browser({ engine })).page();
        await page.goto(`/rule?rule=${rule}&kind=wrong`);
        expect((await page.accessibility()).map((violation) => violation.rule)).toContain(rule);
        await page.goto(`/rule?rule=${rule}&kind=right`);
        expect(await page.accessibility()).toEqual([]);
        await server.close();
      },
      TIMEOUT,
    );
  }
}
