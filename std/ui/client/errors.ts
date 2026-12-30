// The errors of a page that nothing catches, for `std/trace/client_errors.ts`.
import { location, navigator, type PageError, type PageRejection, self } from "./measures.ts";

/** The errors that a page sends: one that fails again and again says nothing new. */
const MOST = 10;
/** The characters of each text, so that the beacon is within the limit of the server. */
const LONGEST_NAME = 100;
const LONGEST_MESSAGE = 1000;
const LONGEST_STACK = 4000;

/** What a page sends of an error. */
export interface SentError {
  path: string;
  island: string;
  name: string;
  message: string;
  stack: string;
}

/** What `error` is for the server. Any value may be thrown in the browser. */
export function sentOf(error: unknown, island: string, path: string): SentError {
  const { name, message, stack = "" } = error instanceof Error ? error : new Error(String(error));
  return {
    path,
    island,
    name: name.slice(0, LONGEST_NAME),
    message: message.slice(0, LONGEST_MESSAGE),
    stack: stack.slice(0, LONGEST_STACK),
  };
}

/** Sends errors to `url`, each one once. */
export class Reporter {
  readonly #url: string;
  readonly #sent = new Set<string>();

  constructor(url: string) {
    this.#url = url;
  }

  report(error: unknown, island: string): void {
    const text = JSON.stringify(sentOf(error, island, location.pathname));
    if (this.#sent.size < MOST && !this.#sent.has(text)) {
      this.#sent.add(text);
      navigator.sendBeacon(this.#url, text);
    }
  }

  /** Sends what nothing catches; `failing` is the island of an error, when it is of one. */
  listen(failing: () => string): void {
    self.addEventListener("error", (event: PageError) => {
      // The browser hides the error of a script of another site, and an image that fails has none.
      if (event.error !== undefined && event.error !== null) {
        this.report(event.error, failing());
      }
    });
    self.addEventListener("unhandledrejection", (event: PageRejection) => {
      this.report(event.reason, "");
    });
  }
}
