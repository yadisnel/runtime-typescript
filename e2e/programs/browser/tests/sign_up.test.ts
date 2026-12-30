import { expect, test, testServer } from "rt:test";
import { browser } from "rt:test/browser";
import { Duration } from "rt:time";

const TIMEOUT = { timeout: Duration.seconds(60) };
const PNG = "89504e47";

for (const engine of ["chromium", "firefox"] as const) {
  test(
    `${engine}: somebody signs up`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      const answer = await page.goto("/");
      expect(answer.status).toBe(200);
      expect(answer.headers.get("content-type")).toBe("text/html; charset=utf-8");
      const name = page.getByLabel("Name");
      await name.fill("Ana María");
      await name.expect().toHaveValue("Ana María");
      await name.expect().toBeFocused();
      await name.expect().toHaveAttribute("name", "name");
      await page.getByRole("textbox", { name: /^email/i }).fill("ana@example.com");
      await page.getByRole("textbox").expect().toHaveCount(2);
      await page.getByTestId("send").click();
      await page.getByRole("heading").expect().toHaveText("Welcome, Ana María");
      await page.getByText(/^welcome/i).expect().toBeVisible();
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: a click waits for its button`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      await page.goto("/late");
      await page.getByRole("button", { name: "Count" }).click();
      // The browser clicks as a person does: a script would add 100.
      await page.getByRole("status").expect().toHaveText("1");
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: the page sees what the browser has`,
    async () => {
      const server = await testServer();
      const seen = async (options: { javaScript?: boolean }): Promise<string> => {
        const viewport = { width: 640 as i32, height: 480 as i32 };
        const shown = {
          engine,
          locale: "es-ES",
          colorScheme: "dark" as const,
          viewport,
          ...options,
        };
        const page = await (await browser(shown)).page();
        await page.goto("/");
        await page.getByText(/^(?:es-ES dark 640|no script)$/).expect().toBeVisible();
        return new TextDecoder().decode((await page.trace()).toUint8Array());
      };
      expect(await seen({})).toContain("\"text\":\"ready 1\"");
      expect((await seen({ javaScript: false })).includes("ready 1")).toBe(false);
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: somebody signs up without the scripts of the page`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine, javaScript: false })).page();
      await page.goto("/");
      await page.getByLabel("Name").fill("Ana");
      await page.getByTestId("send").click();
      await page.getByRole("heading").expect().toHaveText("Welcome, Ana");
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: screenshots`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      await page.goto("/");
      expect((await page.screenshot()).slice(0, 4).toHex()).toBe(PNG);
      expect((await page.screenshot({ fullPage: true })).slice(0, 4).toHex()).toBe(PNG);
      await page.expectScreenshot("the form");
      await server.close();
    },
    TIMEOUT,
  );
}
