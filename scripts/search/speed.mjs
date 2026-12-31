// How fast Lighthouse says that a page is, with its profile of a desktop.
//
//   node speed.mjs <address>
//
// It writes a JSON with the score of the page, up to 100, and with how much of it moved while it loaded.

import { pathToFileURL } from "node:url";

import { launch } from "chrome-launcher";
import lighthouse from "lighthouse";
import desktop from "lighthouse/core/config/desktop-config.js";

import { FLAGS, WHOLE } from "./check.mjs";

/** Loads the page at `address` in a new browser and gives its numbers. */
export async function speedOf(address) {
  const browser = await launch({ chromePath: process.env.CHROME_PATH, chromeFlags: FLAGS, logLevel: "error" });
  try {
    const asked = { port: browser.port, onlyCategories: ["performance"], logLevel: "error" };
    const { categories, audits, runtimeError } = (await lighthouse(address, asked, desktop)).lhr;
    if (runtimeError !== undefined) {
      throw new Error(runtimeError.message);
    }
    return {
      score: Math.round(categories.performance.score * WHOLE),
      layout_shift: audits["cumulative-layout-shift"].numericValue,
    };
  } finally {
    await browser.kill();
  }
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [address] = process.argv.slice(2);
  if (address === undefined) {
    console.error("usage: node speed.mjs <address>");
    process.exit(2);
  }
  console.log(JSON.stringify(await speedOf(address)));
}
