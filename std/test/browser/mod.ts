// `rt:test/browser`: the pages of an application in a real browser.

import { i32 } from "rt:num";

import { Bytes } from "../../bytes/bytes.ts";
import * as base64 from "../../encoding/base64.ts";
import type { JsonValue } from "../../json/value.ts";
import { browserError } from "../errors.ts";
import { textAt } from "../found.ts";
import { onClose, onFailure } from "../mocks.ts";
import { isInTest, noteScreenshot, noteTrace } from "../report.ts";
import { openServer } from "../server.ts";
import { Firefox } from "./bidi.ts";
import { Chromium } from "./cdp.ts";
import type { Engine, Group, PageOptions } from "./engine.ts";
import { Host } from "./host.ts";
import { started, type Wanted } from "./launcher.ts";
import { Locator, textOf } from "./locator.ts";
import type { AriaRole } from "./roles.ts";
import { Sheet } from "./sheet.ts";
import { inTime, lateAction, waited } from "./waits.ts";
import { Wire } from "./wire.ts";

export { type Locator, type LocatorExpectation } from "./locator.ts";
export type { AriaRole } from "./roles.ts";

const USUAL_VIEWPORT = { width: i32(1280), height: i32(720) };

/** Which browser a test opens, and what its pages see of it. */
export interface BrowserOptions {
  /** `chromium` by default. */
  engine?: "chromium" | "firefox";
  /** Whether the browser has no window, which is the default. */
  headless?: boolean;
  /** The size of the pages: 1280 by 720 by default. */
  viewport?: { width: i32; height: i32 };
  /** The language that the pages see, such as `es-ES`. */
  locale?: string;
  /** The colours that the pages see that somebody prefers: `light` by default. */
  colorScheme?: "light" | "dark";
  /** Whether the pages run their scripts, which is the default. */
  javaScript?: boolean;
}

/** Something in a page that a rule of accessibility says that is wrong. */
export interface A11yViolation {
  /** The name of the rule, that of axe-core. */
  readonly rule: string;
  /** The success criterion of WCAG 2.2, such as `1.4.3`. */
  readonly criterion: string;
  readonly level: "A" | "AA";
  readonly message: string;
  /** The tag of the element. */
  readonly element: string;
}

interface Running {
  readonly engine: Engine;
  readonly script: string;
  readonly wire: Wire;
}

/** The browsers that this process has, by what each one was asked for. They run until it ends. */
const running = new Map<string, Promise<Running>>();
let host: Host | undefined;

async function start(wanted: Wanted): Promise<Running> {
  const { address, script, why } = await started(wanted);
  const wire = await Wire.open(address, why);
  const engine = wanted.engine === "firefox" ? await Firefox.open(wire) : new Chromium(wire);
  return { engine, script, wire };
}

/** Whether a browser is starting or runs: one that did not start or that has ended is of no use to the next test. */
async function isThere(known: Promise<Running>): Promise<boolean> {
  const [settled] = await Promise.allSettled([known]);
  return settled.status === "fulfilled" && !settled.value.wire.hasEnded;
}

async function engineOf(wanted: Wanted): Promise<Running> {
  // The pages of Chromium have their own language, colours and scripts; those of Firefox have those of the browser.
  const isShared = wanted.engine === "chromium";
  const key = JSON.stringify(isShared ? [wanted.engine, wanted.headless] : wanted);
  const known = running.get(key);
  // Another test may have started the new one meanwhile.
  if (known !== undefined && !(await isThere(known)) && running.get(key) === known) {
    running.delete(key);
  }
  const own = running.get(key) ?? start(wanted);
  running.set(key, own);
  return await own;
}

/** The address of a page: a path is of the application that `testServer` has open. */
function addressOf(href: string): string {
  if (!href.startsWith("/")) {
    return new URL(href).href;
  }
  if (openServer() === undefined) {
    throw browserError(`${href} is a path of the application, and no \`testServer\` is open`);
  }
  host ??= new Host(() => {
    const server = openServer();
    if (server === undefined) {
      throw browserError("the server of the test is closed");
    }
    return server;
  });
  return new URL(href, host.origin).href;
}

function violationOf(value: JsonValue): A11yViolation {
  return {
    rule: textAt(value, "/rule"),
    criterion: textAt(value, "/criterion"),
    level: textAt(value, "/level") === "A" ? "A" : "AA",
    message: textAt(value, "/message"),
    element: textAt(value, "/element"),
  };
}

/**
 * A page of a browser.
 * @example
 * ```ts
 * async function check(page: Page): Promise<void> {
 *   await page.goto("/");
 *   await page.getByText("Welcome").expect().toBeVisible();
 * }
 * ```
 */
export class Page {
  readonly #sheet: Sheet;

  constructor(sheet: Sheet) {
    this.#sheet = sheet;
  }

  /**
   * Opens an address and waits until it loads. A path is one of the application that `testServer` has open. The answer
   * has the status and the headers of the document, without its body.
   */
  async goto(href: string): Promise<Response> {
    const url = addressOf(href);
    const name = `goto(${JSON.stringify(href)})`;
    return await this.#sheet.act(name, async () => {
      const opening = this.#sheet.tab.goto(url);
      const late = browserError(`${name}: the page has not loaded`);
      const { status, headers } = await inTime(opening, late);
      return new Response(null, { status, headers });
    });
  }

  /** The elements with a role for a screen reader, and with that name when one is given. */
  getByRole(role: AriaRole, options: { name?: string | RegExp } = {}): Locator {
    const { name } = options;
    const query = { by: "role" as const, role };
    return new Locator(this.#sheet, name === undefined ? query : { ...query, name: textOf(name) });
  }

  /** The control that a label names. */
  getByLabel(text: string | RegExp): Locator {
    return new Locator(this.#sheet, { by: "label", ...textOf(text) });
  }

  /** The smallest elements with a text. */
  getByText(text: string | RegExp): Locator {
    return new Locator(this.#sheet, { by: "text", ...textOf(text) });
  }

  /** The elements whose `data-testid` is `id`. */
  getByTestId(id: string): Locator {
    return new Locator(this.#sheet, { by: "testid", id });
  }

  /** A PNG of what the window shows, or of the whole page. */
  async screenshot(options: { fullPage?: boolean } = {}): Promise<Bytes> {
    const image = await this.#sheet.act("screenshot()", async () =>
      await this.#sheet.picture(options.fullPage === true));
    return base64.decode(image);
  }

  /**
   * Compares the window with the image of that name in `__snapshots__/`, once nothing moves. `rt test` does it when the
   * test ends, which fails then; `rt test -u` keeps the new image.
   */
  async expectScreenshot(name: string, options: { maxDiffPixelRatio?: f64 } = {}): Promise<void> {
    const shown = `expectScreenshot(${JSON.stringify(name)})`;
    const { image } = await this.#sheet.act(shown, async () => await this.#still(shown));
    noteScreenshot(name, this.#sheet.engine, image, options.maxDiffPixelRatio ?? 0);
  }

  /** What the rules of WCAG 2.2 A and AA say of the page, which is nothing when it is right. */
  async accessibility(): Promise<A11yViolation[]> {
    const found = await this.#sheet.act("accessibility()", async () =>
      await this.#sheet.ask("rt$.accessibility()"));
    return Array.isArray(found) ? found.map(violationOf) : [];
  }

  /** What the test has done with the page and what the page has done: a text of JSON. */
  async trace(): Promise<Bytes> {
    await this.#sheet.picture(false);
    return Bytes.from(this.#sheet.trace());
  }

  /** A screenshot that is the same twice, without what moves nor the mark of where somebody writes. */
  async #still(name: string): Promise<{ readonly image: string }> {
    let before = "";
    return await waited(
      async () => {
        const missing = textAt(await this.#sheet.ask("rt$.still()"), "/wait");
        if (missing !== "") {
          return missing;
        }
        const image = await this.#sheet.picture(false);
        if (image === before) {
          return { image };
        }
        before = image;
        return "the page does not stay still";
      },
      lateAction(name),
    );
  }
}

/**
 * A browser with cookies and storage of its own.
 * @example
 * ```ts
 * async function home(opened: Browser): Promise<void> {
 *   const page = await opened.page();
 *   await page.goto("/");
 * }
 * ```
 */
export class Browser {
  readonly #group: Group;
  readonly #running: Running;
  readonly #options: PageOptions;

  constructor(group: Group, running: Running, options: PageOptions) {
    this.#group = group;
    this.#running = running;
    this.#options = options;
  }

  /** Opens an empty page. */
  async page(): Promise<Page> {
    const { engine, script } = this.#running;
    const sheet = new Sheet(await this.#group.page(this.#options), engine.name, script);
    const page = new Page(sheet);
    if (isInTest()) {
      onFailure(async () => noteTrace((await page.trace()).toText()));
    }
    return page;
  }
}

/**
 * Opens a browser for the test that runs; one that `beforeAll` opens stays for all the tests.
 * @example
 * ```ts
 * async function screenshot(): Promise<void> {
 *   const chromium = await browser();
 *   const page = await chromium.page();
 *   await page.goto("/");
 *   await page.expectScreenshot("home");
 * }
 * ```
 */
export async function browser(options: BrowserOptions = {}): Promise<Browser> {
  const { engine = "chromium", headless = true, viewport = USUAL_VIEWPORT } = options;
  const { locale, colorScheme = "light", javaScript = true } = options;
  const wanted: Wanted = { engine, headless, locale, colorScheme, javaScript };
  const running = await engineOf(wanted);
  const group = await running.engine.group();
  if (isInTest()) {
    onClose(async () => await group.close());
  }
  return new Browser(group, running, { ...viewport, locale, colorScheme, javaScript });
}
