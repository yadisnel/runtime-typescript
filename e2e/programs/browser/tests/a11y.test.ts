import { readText } from "rt:fs";
import { expect, test, testServer } from "rt:test";
import { type A11yViolation, browser } from "rt:test/browser";
import { Duration } from "rt:time";

for (const engine of ["chromium", "firefox"] as const) {
  test(
    `${engine}: each rule tells the page that breaks it and not the one that is mended`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      const found = async (rule: string, kind: string): Promise<A11yViolation[]> => {
        await page.goto(`/rule?rule=${rule}&kind=${kind}`);
        return await page.accessibility();
      };
      const wrong: string[] = [];
      const [, ...parts] = (await readText("tests/a11y.txt")).split("\n=== ");
      expect(parts.length).toBe(56);
      for (const part of parts) {
        const [rule = ""] = part.split("\n");
        const broken = (await found(rule, "wrong")).map((violation) => violation.rule);
        const mended = (await found(rule, "right")).map((violation) => violation.rule);
        if (!broken.includes(rule) || mended.length > 0) {
          wrong.push(`${rule}: ${broken.join(" ")} / ${mended.join(" ")}`);
        }
      }
      expect(wrong.join("\n")).toBe("");
      await server.close();
    },
    { timeout: Duration.minutes(5) },
  );
}
