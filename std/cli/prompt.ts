// Questions to a person (039 FR-006). They are written to the standard error, so that the output of the program can go to
// a file.

import { notInteractive } from "./errors.ts";
import { terminalIs, terminalLine, terminalWait, terminalWrite } from "./native.ts";
import { STDERR } from "./style.ts";

const STDIN: i64 = 0;

/** Asks and gives the answer without its end of line. */
async function ask(question: string, message: string, isHidden: boolean): Promise<string> {
  if (!terminalIs(STDIN)) {
    throw notInteractive(message);
  }
  terminalWrite(STDERR, question);
  await terminalWait(isHidden);
  const line = terminalLine();
  if (isHidden) {
    terminalWrite(STDERR, "\n");
  }
  if (line === "") {
    throw notInteractive(message);
  }
  return line.replace(/\r?\n$/, "");
}

/** The default answer to a question, and the check of the answers. */
export interface TextOptions {
  default?: string;
  /** What is wrong with an answer, or `null`. The question is asked again. */
  validate?: (s: string) => string | null;
}

/**
 * A text of a line.
 * @example
 * ```ts
 * async function askName(): Promise<string> {
 *   return await prompt.text("Your name");
 * }
 * ```
 */
export async function text(message: string, options: TextOptions = {}): Promise<string> {
  const usual = options.default;
  const question = usual === undefined ? `${message}: ` : `${message} (${usual}): `;
  while (true) {
    const answer = await ask(question, message, false);
    const given = answer === "" ? usual ?? "" : answer;
    const problem = options.validate?.(given) ?? null;
    if (problem === null) {
      return given;
    }
    terminalWrite(STDERR, `${problem}\n`);
  }
}

/**
 * A text that the terminal does not show.
 * @example
 * ```ts
 * async function askPassword(): Promise<string> {
 *   return await prompt.password("Password");
 * }
 * ```
 */
export function password(message: string): Promise<string> {
  return ask(`${message}: `, message, true);
}

/**
 * Yes or no.
 * @example
 * ```ts
 * async function mayDelete(): Promise<boolean> {
 *   return await prompt.confirm("Delete the folder?", { default: false });
 * }
 * ```
 */
export async function confirm(message: string, options: { default?: boolean } = {}): Promise<
  boolean
> {
  const usual = options.default;
  const choices = usual === undefined ? "y/n" : usual ? "Y/n" : "y/N";
  while (true) {
    const answer = (await ask(`${message} (${choices}): `, message, false)).trim().toLowerCase();
    if (answer === "" && usual !== undefined) {
      return usual;
    }
    if (answer === "y" || answer === "yes") {
      return true;
    }
    if (answer === "n" || answer === "no") {
      return false;
    }
    terminalWrite(STDERR, "Answer y or n.\n");
  }
}

/**
 * One of some texts, by its number or as it is written.
 * @example
 * ```ts
 * async function askSize(): Promise<"small" | "large"> {
 *   return await prompt.select("Size", ["small", "large"], { default: "small" });
 * }
 * ```
 */
export async function select<T extends string>(
  message: string,
  choices: readonly T[],
  options: { default?: T } = {},
): Promise<T> {
  if (choices.length === 0) {
    throw new RangeError("select() needs a choice");
  }
  const usual = options.default;
  const list = choices.map((choice, at) => `  ${at + 1}. ${choice}\n`).join("");
  const question = usual === undefined ? "Number: " : `Number (${choices.indexOf(usual) + 1}): `;
  if (terminalIs(STDIN)) {
    terminalWrite(STDERR, `${message}\n${list}`);
  }
  while (true) {
    const answer = (await ask(question, message, false)).trim();
    const chosen = answer === ""
      ? usual
      : choices.find((choice, at) => choice === answer || String(at + 1) === answer);
    if (chosen !== undefined) {
      return chosen;
    }
    terminalWrite(STDERR, `Answer a number from 1 to ${choices.length}.\n`);
  }
}
