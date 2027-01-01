// The web pages in a browser, at every width and in light and dark colours.
import { totp } from "rt:auth";
import { Bytes, Reader } from "rt:bytes";
import { base32 } from "rt:encoding";
import { mail } from "rt:mail";
import { sql } from "rt:sql";
import { expect, test } from "rt:test";
import { browser } from "rt:test/browser";
import { Duration } from "rt:time";

import { useMailer } from "../src/server/links.tsx";
import { begin } from "../src/server/second_factor.ts";
import { manifest, person, publisher, withRegistry } from "./support/registry.ts";

const TIMEOUT = { timeout: Duration.minutes(3) };
const WIDTHS: readonly i32[] = [390, 768, 1024, 1280, 1440];
const PATHS = [
  "/",
  "/search?q=calendar",
  "/@acme/dates",
  "/@acme/dates/1.0.0/docs",
  "/advisories",
  "/account",
  "/device",
  "/nothing",
];
const README = `# Dates\n\n| a | b |\n|---|---|\n| ${"wide ".repeat(40)} | c |\n\n\`\`\`\n${"long_".repeat(80)}\n\`\`\`\n\n${"word".repeat(100)}\n`;
/** Where a PNG has its width, after the signature and the head of its first chunk. */
const PNG_WIDTH = 16;

/** The width of the whole page, which is more than that of the window when something does not fit. */
function widthOf(png: Bytes): number {
  return Number(new Reader(png.slice(PNG_WIDTH)).u32be());
}

for (const colorScheme of ["light", "dark"] as const) {
  for (const width of WIDTHS) {
    test(
      `every page fits in ${width} pixels and keeps the rules of accessibility in ${colorScheme} colours`,
      async () => {
        await withRegistry(async (registry) => {
          const { token } = await publisher("acme");
          await registry.publish(token, manifest("1.0.0", "Reads the days", null, README));
          const height: i32 = 900;
          const window = await browser({ colorScheme, viewport: { width, height } });
          const wrong = await Promise.all(PATHS.map(async (path) => {
            const page = await window.page();
            await page.goto(path);
            const found = await page.accessibility();
            const broken = found.map(({ rule, element }) => `${path} ${rule} ${element}`);
            const wide = widthOf(await page.screenshot({ fullPage: true }));
            return wide > Number(width) ? [...broken, `${path} is ${wide} wide`] : broken;
          }));
          expect(wrong.flat().join("\n")).toBe("");
        });
      },
      TIMEOUT,
    );
  }
}

test(
  "somebody searches a package and reads its page",
  async () => {
    await withRegistry(async (registry) => {
      const { token } = await publisher("acme");
      await registry.publish(token, manifest());
      const page = await (await browser()).page();
      await page.goto("/");
      await page.getByLabel("Search packages").fill("calendar");
      await page.getByRole("button", { name: "Search" }).click();
      await page.getByRole("link", { name: "@acme/dates" }).click();
      await page.getByRole("heading", { name: "@acme/dates" }).expect().toBeVisible();
      await page.getByText("rt add @acme/dates").expect().toBeVisible();
    });
  },
  TIMEOUT,
);

test(
  "somebody who signs in finds the buttons of the passkeys",
  async () => {
    await withRegistry(async () => {
      const mailer = mail.test();
      useMailer(mailer);
      const account = await person("ann@example.com");
      const height: i32 = 900;
      const width: i32 = 390;
      const page = await (await browser({ viewport: { width, height } })).page();
      await page.goto("/account");
      await page.getByLabel("Email address").fill("ann@example.com");
      await page.getByRole("button", { name: "Send me a link" }).click();
      await page.getByRole("heading", { name: "Check your email" }).expect().toBeVisible();
      const sent = mailer.sent.at(-1)?.text ?? "";
      await page.goto(/\/account\/link\/open\?token=[\w-]+/.exec(sent)?.[0] ?? "");
      await page.getByRole("button", { name: "Create a passkey" }).expect().toBeVisible();
      expect(await page.accessibility()).toEqual([]);

      const uri = await begin(account, "ann@example.com");
      const secret = base32.decode(new URL(uri).searchParams.get("secret") ?? "");
      await page.getByLabel("Six-digit code").fill(totp.generate(secret));
      await page.getByRole("button", { name: "Check the code" }).click();
      await page.getByLabel("Name of the passkey").expect().toBeVisible();
      await page.getByRole("button", { name: "Create a passkey" }).expect().toBeVisible();
      expect(await page.accessibility()).toEqual([]);
      expect(Number(widthOf(await page.screenshot({ fullPage: true })))).toBe(390);
      expect((await sql<{ id: string }>`select id from passkeys`).length).toBe(0);
    });
  },
  TIMEOUT,
);
