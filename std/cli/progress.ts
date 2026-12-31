// The progress of a long task, in the standard error: a line that is written again in a terminal, and plain
// lines anywhere else.

import { displayWidth } from "rt:text";

import { terminalColumns, terminalIs, terminalWrite } from "./native.ts";
import { STDERR } from "./style.ts";

/** The least time between two frames, in milliseconds: 20 a second. */
const FRAME = 50;
const CELLS = 30;
/** Where there is no terminal, a line for each tenth of the whole. */
const STEPS = 10;
const TURNS = ["|", "/", "-", "\\"];
/** Goes to the start of the line and deletes it. */
const CLEAR = "\r\u001b[2K";

/** The part of a line that fits in the terminal: only the last of several lines would be deleted by the next frame. */
function fitted(line: string): string {
  const columns = Number(terminalColumns(STDERR));
  if (columns === 0 || displayWidth(line) < columns) {
    return line;
  }
  let [text, width] = ["", 0];
  for (const sign of line) {
    width += Number(displayWidth(sign));
    if (width >= columns) {
      break;
    }
    text += sign;
  }
  return text;
}

/**
 * A bar in the terminal that fills as the work goes on.
 * @example
 * ```ts
 * const bar = progress.bar({ total: 2, label: "files" });
 * bar.update(1);
 * bar.finish();
 * ```
 */
export class ProgressBar {
  readonly #whole: number;
  readonly #isTerminal = terminalIs(STDERR);
  #label: string;
  #done = 0;
  #drawnAt = Number.NEGATIVE_INFINITY;
  #step = 0;
  #isFinished = false;

  constructor(total: i64, label: string = "") {
    this.#whole = Math.max(Number(total), 0);
    this.#label = label;
    this.#draw();
  }

  /** Says how much is done, and with what label from now on. */
  update(done: i64, label?: string): void {
    if (this.#isFinished) {
      return;
    }
    this.#done = Math.min(Math.max(Number(done), 0), this.#whole);
    this.#label = label ?? this.#label;
    this.#draw();
  }

  /** Ends the bar, with a message in its place or as it is. */
  finish(message?: string): void {
    if (this.#isFinished) {
      return;
    }
    this.#isFinished = true;
    const last = message ?? this.#line();
    terminalWrite(STDERR, this.#isTerminal ? `${CLEAR}${last}\n` : `${last}\n`);
  }

  #part(): number {
    return this.#whole === 0 ? 1 : this.#done / this.#whole;
  }

  #line(): string {
    const count = `${Math.floor(this.#part() * 100)}% ${this.#done}/${this.#whole}`;
    const start = this.#label === "" ? "" : `${this.#label} `;
    if (!this.#isTerminal) {
      return `${start}${count}`;
    }
    const full = Math.floor(this.#part() * CELLS);
    return `${start}[${"#".repeat(full)}${".".repeat(CELLS - full)}] ${count}`;
  }

  #draw(): void {
    if (this.#isTerminal) {
      const now = Date.now();
      if (now - this.#drawnAt >= FRAME) {
        this.#drawnAt = now;
        terminalWrite(STDERR, `${CLEAR}${fitted(this.#line())}`);
      }
      return;
    }
    const step = Math.floor(this.#part() * STEPS);
    // The end is the line of `finish`.
    if (step > this.#step && step < STEPS) {
      this.#step = step;
      terminalWrite(STDERR, `${this.#line()}\n`);
    }
  }
}

/**
 * A line in the terminal that moves while something takes an unknown time.
 * @example
 * ```ts
 * const spinner = progress.spinner("connecting");
 * spinner.stop();
 * ```
 */
export class Spinner {
  readonly #label: string;
  #timer: ReturnType<typeof setInterval> | undefined;
  #turn = 0;

  constructor(label: string) {
    this.#label = label;
    if (terminalIs(STDERR)) {
      this.#draw();
      this.#timer = setInterval(() => this.#draw(), FRAME * 2);
    } else {
      terminalWrite(STDERR, `${label}\n`);
    }
  }

  /** Ends the spinner, with a message in its place. */
  stop(message?: string): void {
    const isDrawn = this.#timer !== undefined;
    clearInterval(this.#timer);
    this.#timer = undefined;
    const clear = isDrawn ? CLEAR : "";
    terminalWrite(STDERR, message === undefined ? clear : `${clear}${message}\n`);
  }

  #draw(): void {
    const line = `${TURNS[this.#turn % TURNS.length] ?? ""} ${this.#label}`;
    terminalWrite(STDERR, `${CLEAR}${fitted(line)}`);
    this.#turn += 1;
  }
}

/**
 * A bar for a task whose size is known.
 * @example
 * ```ts
 * const bar = progress.bar({ total: 3, label: "files" });
 * bar.update(1);
 * bar.update(2);
 * bar.finish("done");
 * ```
 */
export function bar(options: { total: i64; label?: string }): ProgressBar {
  return new ProgressBar(options.total, options.label);
}

/**
 * Something that turns while a task goes on.
 * @example
 * ```ts
 * const spinner = progress.spinner("connecting");
 * spinner.stop("connected");
 * ```
 */
export function spinner(label: string): Spinner {
  return new Spinner(label);
}
