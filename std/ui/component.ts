// The calls of the components, and what they ask of the page around them.
import type { Ctx } from "../web/context.ts";
import { nearest } from "./around.ts";
import { type Element, Html, type Output } from "./html.ts";

/** The code of a component that asks for what is around it when nobody renders it. */
const NO_CONTEXT = "ERR_UI_CONTEXT";

/** What the calls of `resource` of a component asked for, in order: it finds it here when it runs again. */
class Requests {
  readonly #all: object[] = [];
  /** How many calls it has made this time. */
  #next: i32 = 0;

  /** What the next call asked for, or what `ask` gives the first time. */
  take(ask: () => object): object {
    const known = this.#all[this.#next];
    this.#next += 1;
    if (known !== undefined) {
      return known;
    }
    const asked = ask();
    this.#all.push(asked);
    return asked;
  }

  restart(): void {
    this.#next = 0;
  }
}

/** What a component throws when it reads a value that is not there yet. */
export class Suspended extends Error {
  readonly #until: Promise<void>;
  readonly #requests: Requests;

  constructor(until: Promise<void>, requests: Requests) {
    super("A component read a resource before it has a value");
    this.#until = until;
    this.#requests = requests;
  }

  /** Writes in `to` what `component` gives when it has the value. */
  again(to: Output, component: () => Element): void {
    to.later(this.#ready(component));
  }

  async #ready(component: () => Element): Promise<Element> {
    await this.#until;
    return new Html((to) => {
      this.#requests.restart();
      run(to, this.#requests, component);
    });
  }
}

/** Whether a component runs: none does after its first `await`. */
let isRunning = false;
/** What the component that runs asked for. */
let current: Requests | null = null;
/** The request of the page that has the component that runs. */
let ctx: Ctx | null = null;
/** The locale of that page when no request says it. */
let locale = "";

function check(): void {
  if (!isRunning) {
    const error = new Error("A component asks for this before its first 'await'");
    error.code = NO_CONTEXT;
    throw error;
  }
}

/** What the component that runs asked for. */
export function requests(): Requests {
  check();
  current ??= new Requests();
  return current;
}

/** The request of the page of the component that runs; none for a page that no route has. */
export function requestOfComponent(): Ctx | null {
  check();
  return ctx;
}

/** The locale of the page of the component that runs, when what is kept of it says it; else, empty. */
export function localeOfComponent(): string {
  check();
  return locale;
}

/** What the nearest component of `key` around the one that runs gave. */
export function given(key: object): unknown {
  check();
  return nearest(key)?.value;
}

/** Writes in `to` what `component` gives. */
export function writeComponent(to: Output, component: () => Element): void {
  run(to, null, component);
}

function run(to: Output, known: Requests | null, component: () => Element): void {
  const wasRunning = isRunning;
  const outer = current;
  const outerCtx = ctx;
  const outerLocale = locale;
  isRunning = true;
  current = known;
  ({ ctx, locale } = to.page);
  let given: Element = null;
  try {
    given = component();
  } catch (error) {
    if (!(error instanceof Suspended)) {
      throw error;
    }
    error.again(to, component);
  } finally {
    isRunning = wasRunning;
    current = outer;
    ctx = outerCtx;
    locale = outerLocale;
  }
  to.element(given);
}
