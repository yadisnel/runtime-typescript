// The elements of a page as somebody finds them, and what a test does with them and expects of them.

import { type JsonValue, pointed } from "../../json/value.ts";
import { browserError, ExpectationError } from "../errors.ts";
import { listAt, numberAt, textAt } from "../found.ts";
import type { Sheet } from "./sheet.ts";
import { lateAction, waited } from "./waits.ts";

/** A text that has to be whole, or a pattern. */
interface Text {
  readonly text?: string;
  readonly pattern?: string;
  readonly flags?: string;
}

/** What finds the elements, as the script of the page takes it. */
interface Query {
  readonly by: "role" | "label" | "text" | "testid";
  readonly role?: string;
  readonly name?: Text;
  readonly text?: string;
  readonly pattern?: string;
  readonly flags?: string;
  readonly id?: string;
}

export function textOf(asked: string | RegExp): Text {
  return typeof asked === "string"
    ? { text: asked }
    : { pattern: asked.source, flags: asked.flags };
}

function shownText({ text, pattern = "", flags = "" }: Text): string {
  return text === undefined ? `/${pattern}/${flags}` : JSON.stringify(text);
}

/** A locator as a test writes it. */
function shownQuery(query: Query): string {
  switch (query.by) {
    case "role": {
      const name = query.name === undefined ? "" : `, { name: ${shownText(query.name)} }`;
      return `getByRole(${JSON.stringify(query.role ?? "")}${name})`;
    }
    case "label":
      return `getByLabel(${shownText(query)})`;
    case "text":
      return `getByText(${shownText(query)})`;
    default:
      return `getByTestId(${JSON.stringify(query.id ?? "")})`;
  }
}

const clean = (text: string): string => text.replace(/\s+/g, " ").trim();

function agrees(value: string, expected: string | RegExp): boolean {
  return typeof expected === "string"
    ? value === expected
    : new RegExp(expected.source, expected.flags.replace(/[gy]/g, "")).test(value);
}

const shownExpected = (expected: string | RegExp): string =>
  typeof expected === "string" ? JSON.stringify(expected) : String(expected);

/**
 * The elements that a query finds when it is used.
 * @example
 * ```ts
 * async function signIn(page: Page): Promise<void> {
 *   await page.getByLabel("Email").fill("ada@example.com");
 *   await page.getByRole("button", { name: "Sign in" }).click();
 * }
 * ```
 */
export class Locator {
  readonly #sheet: Sheet;
  readonly #query: Query;

  constructor(sheet: Sheet, query: Query) {
    this.#sheet = sheet;
    this.#query = query;
  }

  /** Clicks on the element once it is on the page, visible, still, enabled and with nothing over it. */
  async click(): Promise<void> {
    const name = `${shownQuery(this.#query)}.click()`;
    await this.#sheet.act(name, async () => {
      const asked = `rt$.clickable(${JSON.stringify(this.#query)})`;
      const at = await waited(async () => await this.#given(asked), lateAction(name));
      await this.#sheet.tab.click(numberAt(at.answer, "/x"), numberAt(at.answer, "/y"));
    });
  }

  /** Writes `value` in the place of what a control has. */
  async fill(value: string): Promise<void> {
    const name = `${shownQuery(this.#query)}.fill(${JSON.stringify(value)})`;
    await this.#sheet.act(name, async () => {
      const asked = `rt$.fill(${JSON.stringify(this.#query)}, ${JSON.stringify(value)})`;
      const { answer } = await waited(async () => await this.#given(asked), lateAction(name));
      const error = textAt(answer, "/error");
      if (error !== "") {
        throw browserError(`${name}: ${error}`);
      }
    });
  }

  /** What a test expects of the element; each question waits until it is so. */
  expect(): LocatorExpectation {
    return new LocatorExpectation(this.#sheet, this.#query);
  }

  /** The answer of the page to an action, or what it waits for. */
  async #given(code: string): Promise<{ readonly answer: JsonValue } | string> {
    const answer = await this.#sheet.ask(code);
    return textAt(answer, "/wait") || { answer };
  }
}

/** What an element is like when a question looks at it, or what is missing. */
type Look = (state: JsonValue) => string;

/**
 * The questions of a test about an element.
 * @example
 * ```ts
 * async function check(page: Page): Promise<void> {
 *   await page.getByRole("listitem").expect().toHaveCount(3);
 * }
 * ```
 */
export class LocatorExpectation {
  readonly #sheet: Sheet;
  readonly #query: Query;

  constructor(sheet: Sheet, query: Query) {
    this.#sheet = sheet;
    this.#query = query;
  }

  async toBeVisible(): Promise<void> {
    await this.#one("toBeVisible()", (state) => {
      return pointed(state, "/isVisible") === true ? "" : "it is not visible";
    });
  }

  /** Its text, with each run of spaces as one, is that one or matches a pattern. */
  async toHaveText(expected: string | RegExp): Promise<void> {
    const wanted = typeof expected === "string" ? clean(expected) : expected;
    await this.#one(
      `toHaveText(${shownExpected(expected)})`,
      (state) => {
        const text = textAt(state, "/text");
        return agrees(text, wanted) ? "" : `its text is ${JSON.stringify(text)}`;
      },
    );
  }

  /** The value of a control is that one or matches a pattern. */
  async toHaveValue(expected: string | RegExp): Promise<void> {
    await this.#one(
      `toHaveValue(${shownExpected(expected)})`,
      (state) => {
        const value = pointed(state, "/value");
        if (typeof value !== "string") {
          return "it has no value";
        }
        return agrees(value, expected) ? "" : `its value is ${JSON.stringify(value)}`;
      },
    );
  }

  async toHaveAttribute(name: string, expected: string | RegExp): Promise<void> {
    const question = `toHaveAttribute(${JSON.stringify(name)}, ${shownExpected(expected)})`;
    await this.#one(
      question,
      (state) => {
        const value = pointed(state, "/attribute");
        if (typeof value !== "string") {
          return "it does not have the attribute";
        }
        return agrees(value, expected) ? "" : `the attribute is ${JSON.stringify(value)}`;
      },
      name,
    );
  }

  /** So many elements of the page are that. */
  async toHaveCount(count: i64): Promise<void> {
    await this.#ask(
      `toHaveCount(${count})`,
      (state) => {
        const found = numberAt(state, "/count");
        return found === count ? "" : `there are ${found}`;
      },
    );
  }

  /** What somebody writes goes to it. */
  async toBeFocused(): Promise<void> {
    await this.#one("toBeFocused()", (state) => {
      return pointed(state, "/isFocused") === true ? "" : "it does not have the focus";
    });
  }

  /** Asks something of the only element. */
  async #one(question: string, look: Look, attribute?: string): Promise<void> {
    await this.#ask(
      question,
      (state) => {
        const count = numberAt(state, "/count");
        if (count === 1) {
          return look(state);
        }
        const shown = listAt(state, "/shown")
          .filter((element) => typeof element === "string")
          .join(", ");
        return count === 0 ? "nothing in the page is that" : `${count} elements are that: ${shown}`;
      },
      attribute,
    );
  }

  async #ask(question: string, look: Look, attribute?: string): Promise<void> {
    const name = `${shownQuery(this.#query)}.expect().${question}`;
    const extra = attribute === undefined ? "" : `, ${JSON.stringify(attribute)}`;
    const code = `rt$.state(${JSON.stringify(this.#query)}${extra})`;
    await this.#sheet.act(name, async () => {
      await waited(
        async () => look(await this.#sheet.ask(code)) || {},
        (missing) => new ExpectationError(`expected ${name}, but ${missing}`),
      );
    });
  }
}
