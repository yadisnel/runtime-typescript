// A page with the script of rt in it, and the trace of what a test does with it (055 FR-012, FR-015).

import { type JsonValue, valueOf } from "../../json/value.ts";
import { testTime } from "../native.ts";
import type { Tab } from "./engine.ts";
import { since } from "./waits.ts";

/** What the script says when a new document does not have it yet. */
const ABSENT = "absent";
/** How many times a question is asked again when the page changes in the middle. */
const TURNS = 20;

/** Something that a test did. */
interface Action {
  readonly at: number;
  readonly name: string;
  readonly took: number;
  readonly error: string;
}

/** An image of the page at a time, as a PNG in base 64. */
interface Picture {
  readonly at: number;
  readonly image: string;
}

export class Sheet {
  readonly tab: Tab;
  /** The name of the browser. */
  readonly engine: string;
  readonly #script: string;
  readonly #start = testTime();
  readonly #actions: Action[] = [];
  readonly #pictures: Picture[] = [];

  constructor(tab: Tab, engine: string, script: string) {
    this.tab = tab;
    this.engine = engine;
    this.#script = script;
  }

  /** The answer of the script of the page to a question. */
  async ask(question: string): Promise<JsonValue> {
    const code =
      `(async () => typeof rt$ === "undefined" ? ${JSON.stringify(ABSENT)} : ` +
      `JSON.stringify(await ${question}))()`;
    for (let turn = 1;; turn += 1) {
      try {
        const answer = await this.tab.evaluate(code);
        if (answer !== ABSENT) {
          return valueOf(answer || "null");
        }
        await this.tab.evaluate(`globalThis.rt$ = ${this.#script}; ""`);
      } catch (error) {
        // Another document came while the script ran, and the question is for that one.
        if (turn === TURNS) {
          throw error;
        }
      }
    }
  }

  /** Does something that the trace tells. */
  async act<T>(name: string, work: () => Promise<T>): Promise<T> {
    const start = testTime();
    let failure = "";
    try {
      return await work();
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
      throw error;
    } finally {
      this.#actions.push({ at: this.#time(start), name, took: since(start), error: failure });
    }
  }

  /** A screenshot, which the trace keeps. */
  async picture(isWhole: boolean): Promise<string> {
    const image = await this.tab.screenshot(isWhole);
    this.#pictures.push({ at: this.#time(testTime()), image });
    return image;
  }

  /** The trace until now: a text of JSON. */
  trace(): string {
    const { lines, exchanges } = this.tab.notes;
    return JSON.stringify({
      engine: this.engine,
      actions: this.#actions,
      network: exchanges.map((exchange) => ({ ...exchange, at: this.#time(exchange.at) })),
      console: lines.map((line) => ({ ...line, at: this.#time(line.at) })),
      screenshots: this.#pictures,
    });
  }

  /** The milliseconds from the start of the page to a time. */
  #time(at: number): number {
    return since(this.#start) - since(at);
  }
}
