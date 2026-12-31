// A browser that does not start the first time.
import { expect, test } from "rt:test";
import { browser } from "rt:test/browser";
import { Duration } from "rt:time";

const TIMEOUT = { timeout: Duration.seconds(60) };

test(
  "the first time it does not start",
  async () => {
    await expect(browser()).rejects.toThrow("did not start");
  },
  TIMEOUT,
);

test(
  "the next test has another one",
  async () => {
    await (await browser()).page();
  },
  TIMEOUT,
);
