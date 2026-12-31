// A browser with a window, where there is no screen to show it.
import { expect, test } from "rt:test";
import { browser } from "rt:test/browser";
import { Duration } from "rt:time";

const TIMEOUT = { timeout: Duration.seconds(60) };

for (const engine of ["chromium", "firefox"] as const) {
  test(
    `${engine}: a window needs a screen`,
    async () => {
      await expect(browser({ engine, headless: false })).rejects.toThrow("did not start");
      // The same browser needs none without its window.
      await (await browser({ engine, headless: true })).page();
    },
    TIMEOUT,
  );
}
