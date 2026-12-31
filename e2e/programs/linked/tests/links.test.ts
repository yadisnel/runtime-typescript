// A link opens its page once, in the browser that asked for it and before its fifteen minutes end.
import { expect, mockClock, test, testServer } from "rt:test";
import { browser, type Page } from "rt:test/browser";
import { Duration } from "rt:time";

import { mailer } from "../src/main.ts";

const TIMEOUT = { timeout: Duration.seconds(60) };

/** The path of the link of the last email. */
function lastLink(): string {
  const path = /\/enter\?token=[\w-]+/.exec(mailer.sent.at(-1)?.text ?? "")?.[0];
  if (path === undefined) {
    throw new Error("the last email has no link");
  }
  return path;
}

async function opens(page: Page, path: string, who: string): Promise<void> {
  await page.goto(path);
  await page.getByText(who).expect().toBeVisible();
}

for (const [own, another] of [["chromium", "firefox"], ["firefox", "chromium"]] as const) {
  test(
    `a link that ${own} asks for is of nobody in ${another}, and works once`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine: own })).page();
      const others = await (await browser({ engine: another })).page();
      await opens(page, "/ask", "sent");
      const link = lastLink();
      await opens(others, link, "nobody");
      await opens(page, link, "ana@example.com");
      await opens(page, link, "nobody");
      await server.close();
    },
    TIMEOUT,
  );
}

test("a link ends after fifteen minutes", async () => {
  const clock = mockClock();
  const server = await testServer();
  const openedAfter = async (time: Duration): Promise<string> => {
    const asked = await server.fetch("/ask");
    const cookie = asked.headers.get("set-cookie")?.split(";")[0] ?? "";
    const link = lastLink();
    await clock.advance(time);
    return await (await server.fetch(link, { headers: { cookie } })).text();
  };
  expect(await openedAfter(Duration.millis(15 * 60_000 - 1))).toBe("ana@example.com");
  expect(await openedAfter(Duration.minutes(15))).toBe("nobody");
  await server.close();
});
