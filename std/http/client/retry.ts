// When a request goes again, and after how long (034 FR-004).
import { NetError } from "../../net/errors.ts";
import { Duration } from "../../time/duration.ts";
import { parseHttpDate } from "../../time/http.ts";
import { numberOf } from "../../time/native.ts";

export interface RetryOptions {
  /** How many times the request goes in all. */
  attempts?: i32;
  backoff?: "fixed" | "exponential";
  base?: Duration;
  max?: Duration;
  jitter?: boolean;
}

const ATTEMPTS: i32 = 3;
const BASE: Duration = Duration.millis(100);
const MAX: Duration = Duration.seconds(10);

const IDEMPOTENT = ["GET", "HEAD", "OPTIONS", "PUT", "DELETE"];
/** The statuses of a server that may answer well later. */
const FOR_LATER = [429, 502, 503, 504];
/** The errors of a connection that did not start or that ended. */
const OF_CONNECTION = [
  "ECONNREFUSED",
  "ECONNRESET",
  "ECONNABORTED",
  "EPIPE",
  "EHOSTUNREACH",
  "ENETUNREACH",
  "EAI_AGAIN",
];

const DIGITS = /^\d+$/;

/** The attempts of a request. */
export class Attempts {
  #left: i32;
  #made: i32 = 0;
  readonly #options: RetryOptions;

  constructor(method: string, options: RetryOptions) {
    this.#left = IDEMPOTENT.includes(method) ? options.attempts ?? ATTEMPTS : 1;
    this.#options = options;
  }

  /** The milliseconds before the next attempt. */
  #wait(): number {
    const { backoff = "exponential", base = BASE, max = MAX, jitter = true } = this.#options;
    const grown = base.totalMillis() * (backoff === "fixed" ? 1 : 2 ** (this.#made - 1));
    const wait = Math.min(grown, max.totalMillis());
    return jitter ? wait * Math.random() : wait;
  }

  /** Counts an attempt that did not go well; whether there is another one. */
  #next(): boolean {
    this.#left -= 1;
    this.#made += 1;
    return this.#left > 0;
  }

  /** The milliseconds before the request goes again after an error, or `null` when it does not. */
  afterError(error: unknown): number | null {
    const isOfConnection = error instanceof NetError && OF_CONNECTION.includes(error.code);
    return isOfConnection && this.#next() ? this.#wait() : null;
  }

  /** The same after an answer with its `Retry-After`. */
  afterStatus(status: i32, retryAfter: string | null): number | null {
    if (!FOR_LATER.includes(status) || !this.#next()) {
      return null;
    }
    return (retryAfter === null ? null : readRetryAfter(retryAfter)) ?? this.#wait();
  }
}

/** The milliseconds of a `Retry-After` (RFC 9110, section 10.2.3), or `null` when it is neither seconds nor a date. */
function readRetryAfter(text: string): number | null {
  if (DIGITS.test(text)) {
    return Number(text) * 1000;
  }
  try {
    return Math.max(0, numberOf(parseHttpDate(text).epochMillis) - Date.now());
  } catch {
    return null;
  }
}

export function waitFor(millis: number): Promise<void> {
  return new Promise((resolve) => {
    setTimeout(resolve, millis);
  });
}
