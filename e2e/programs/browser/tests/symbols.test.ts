// What `rt:test/browser` promises of each of its symbols, in both browsers.
import { Bytes, Reader } from "rt:bytes";
import * as base64 from "rt:encoding/base64";
import { expect, test, testServer } from "rt:test";
import { browser, type Page } from "rt:test/browser";
import { Duration } from "rt:time";
import { validate } from "rt:validate";

const TIMEOUT = { timeout: Duration.seconds(60) };
const NOT_DONE = "ERR_TEST_BROWSER";
/** Where a PNG has its width and its height, after the signature and the head of its first chunk. */
const PNG_SIZE = 16;
const SMALL = { width: 320 as i32, height: 240 as i32 };

interface Trace {
  engine: string;
  actions: { at: number; name: string; took: number; error: string }[];
  network: { at: number; method: string; url: string; status: number }[];
  console: { at: number; level: string; text: string }[];
  screenshots: { at: number; image: string }[];
}

async function traceOf(page: Page): Promise<Trace> {
  return validate<Trace>(JSON.parse((await page.trace()).toText()));
}

function sizeOf(png: Bytes): number[] {
  const reader = new Reader(png.slice(PNG_SIZE));
  return [Number(reader.u32be()), Number(reader.u32be())];
}

for (const engine of ["chromium", "firefox"] as const) {
  test(
    `${engine}: a label, an attribute or another element names a control`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      await page.goto("/parts");
      await page.getByLabel(/^first/i).expect().toHaveAttribute("id", "first");
      await page.getByLabel("Nickname").expect().toHaveAttribute("id", "nick");
      await page.getByLabel("Home town").expect().toHaveAttribute("id", "town");
      // A string is the whole label.
      await page.getByLabel("First").expect().toHaveCount(0);
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: a role is of what a screen reader tells, and a text of the smallest element`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      await page.goto("/parts");
      await page.getByRole("button", { name: "Secret" }).expect().toHaveCount(0);
      await page.getByText("Secret").expect().toHaveCount(1);
      // What the style writes is in the name, and the address of an image is not.
      await page.getByRole("button", { name: "Keep" }).expect().toHaveAttribute("id", "keep");
      await page
        .getByRole("button", { name: "More (a / b)" })
        .expect()
        .toHaveAttribute("id", "more");
      await page.getByRole("button", { name: "Starred" }).expect().toHaveAttribute("id", "star");
      await page.getByText("Good day").expect().toHaveAttribute("id", "greeting");
      await page.getByText("Good").expect().toHaveCount(0);
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: a page opens by its path or its address, and a path needs the application`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      expect((await page.goto("/lost")).status).toBe(404);
      await page.goto("/late");
      const address =
        (await traceOf(page)).network.map(({ url }) => url).find((url) => url.endsWith("/late")) ??
        "";
      expect(address).toMatch(/^http:\/\/localhost:\d+\/late$/);
      expect((await page.goto(address.replace("/late", "/parts"))).status).toBe(200);
      await page.getByRole("heading").expect().toHaveText("Parts");
      await server.close();
      await expect(page.goto("/parts")).rejects.toThrowCode(NOT_DONE);
    },
    TIMEOUT,
  );

  test(
    `${engine}: a page that does not load in five seconds is an error`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      await expect(page.goto("/slow")).rejects.toThrow('goto("/slow"): the page has not loaded');
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: a text waits for its control, and the page hears it`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      await page.goto("/parts");
      const notes = page.getByRole("textbox", { name: "Notes" });
      await notes.expect().toHaveAttribute("readonly", "");
      await page.getByRole("button", { name: "Write" }).click();
      await notes.fill("two\nlines");
      await notes.expect().toHaveValue("two\nlines");
      await page.getByRole("status").expect().toHaveText("input change");
      const heading = page.getByRole("heading").fill("Other");
      await expect(heading).rejects.toThrow("takes no text");
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: a click waits until nothing covers its element and it is still`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      await page.goto("/busy");
      await page.getByRole("button", { name: "Cover" }).click();
      await page.getByRole("button", { name: "Under" }).click();
      await page.getByRole("status").expect().toHaveText("free");
      await page.getByRole("button", { name: "Move" }).click();
      await page.getByRole("button", { name: "Runner" }).click();
      await page.getByRole("status").expect().toHaveText("still");
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: each question takes a pattern, and says what it found when it is not so`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      await page.goto("/parts");
      const first = page.getByLabel("First name");
      await page.getByRole("heading").expect().toHaveText(/^part/i);
      await first.expect().toHaveValue(/^A/);
      await first.expect().toHaveAttribute("id", /^fir/);
      await Promise.all([
        expect(page.getByTestId("ghost").expect().toBeVisible()).rejects.toThrow("is not visible"),
        expect(page.getByRole("heading").expect().toHaveText("Part")).rejects.toThrow(
          'its text is "Parts"',
        ),
        expect(first.expect().toHaveValue("Eva")).rejects.toThrow('its value is "Ana"'),
        expect(first.expect().toHaveAttribute("id", "last")).rejects.toThrow(
          'the attribute is "first"',
        ),
        expect(page.getByRole("heading").expect().toHaveCount(2)).rejects.toThrow("there are 1"),
        expect(first.expect().toBeFocused()).rejects.toThrow("does not have the focus"),
        expect(page.getByRole("textbox").expect().toBeVisible()).rejects.toThrow(
          "4 elements are that",
        ),
        expect(page.getByText("Nowhere").expect().toBeVisible()).rejects.toThrowCode(
          "ERR_EXPECTATION",
        ),
      ]);
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: a screenshot is of the window or of the whole page`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine, viewport: SMALL })).page();
      await page.goto("/box");
      expect(sizeOf(await page.screenshot())).toEqual([320, 240]);
      const [, height = 0] = sizeOf(await page.screenshot({ fullPage: true }));
      expect(height).toBeGreaterThan(2000);
      await server.close();
    },
    TIMEOUT,
  );

  for (const [kind, options] of [["some", { maxDiffPixelRatio: 0.1 }], ["no", {}]] as const) {
    test(
      `${engine}: a box with ${kind} room for changes`,
      async () => {
        const server = await testServer();
        const page = await (await browser({ engine, viewport: SMALL })).page();
        await page.goto("/box");
        await page.expectScreenshot("the box", options);
        await server.close();
      },
      TIMEOUT,
    );
  }

  test(
    `${engine}: what breaks a rule comes with its criterion, its level and its element`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      await page.goto("/rule?rule=image-alt&kind=wrong");
      expect(await page.accessibility()).toEqual([
        {
          rule: "image-alt",
          criterion: "1.1.1",
          level: "A",
          message: "it has no `alt`",
          element: '<img src="data:,">',
        },
      ]);
      await page.goto("/rule?rule=meta-viewport&kind=wrong");
      const [found] = await page.accessibility();
      expect(`${found?.rule} ${found?.criterion} ${found?.level}`).toBe("meta-viewport 1.4.4 AA");
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: the trace tells what the test and the page have done`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      await page.goto("/");
      const wrong = page.getByRole("heading").fill("Other");
      await expect(wrong).rejects.toThrowCode(NOT_DONE);
      const trace = await traceOf(page);
      expect(trace.engine).toBe(engine);
      const [opened, failed] = trace.actions;
      expect(opened?.name).toBe('goto("/")');
      expect(opened?.error).toBe("");
      expect(opened?.took ?? 0).toBeGreaterThan(0);
      expect(failed?.name).toBe('getByRole("heading").fill("Other")');
      expect(failed?.error ?? "").toContain("takes no text");
      const asked = trace.network.find(({ url }) => new URL(url).pathname === "/");
      expect(`${asked?.method} ${asked?.status}`).toBe("GET 200");
      expect(trace.console.map(({ text }) => text)).toContain("ready 1");
      const [picture] = trace.screenshots;
      expect(sizeOf(base64.decode(picture?.image ?? ""))).toEqual([1280, 720]);
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: the pages of a browser share its cookies, and another browser has its own`,
    async () => {
      const server = await testServer();
      const one = await browser({ engine });
      const page = await one.page();
      await page.goto("/");
      await page.getByLabel("Name").fill("Ana");
      await page.getByTestId("send").click();
      await page.getByRole("heading").expect().toHaveText("Welcome, Ana");
      const asked = (await traceOf(page)).network.map(
        ({ method, url, status }) => `${method} ${new URL(url).pathname} ${status}`,
      );
      expect(asked).toContain("POST /sign-up 303");
      expect(asked).toContain("GET /welcome 200");
      const [same, other] = [await one.page(), await (await browser({ engine })).page()];
      await same.goto("/welcome");
      await same.getByRole("heading").expect().toHaveText("Welcome, Ana");
      await other.goto("/welcome");
      await other.getByRole("heading").expect().toHaveText("Welcome, nobody");
      await server.close();
    },
    TIMEOUT,
  );
}
