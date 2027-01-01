// A browser that does not start the first time. The tests of a file run in any order, so each one counts.
import { expect, test } from "rt:test";
import { browser } from "rt:test/browser";
import { Duration } from "rt:time";

const TIMEOUT = { timeout: Duration.seconds(60) };
let tries = 0;

/** The first test to ask has no browser, and the one after it has another one. */
async function ask(): Promise<void> {
  tries += 1;
  if (tries === 1) {
    await expect(browser()).rejects.toThrow("did not start");
  } else {
    await (await browser()).page();
  }
}

test("one of the two has no browser", ask, TIMEOUT);

test("the other one has it", ask, TIMEOUT);
