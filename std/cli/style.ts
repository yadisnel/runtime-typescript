// The styles of a terminal (039 FR-006), and nothing but the text where there is none.

import { terminalIs } from "./native.ts";
import { environment } from "./process.ts";

/** The number of a stream in the system. */
export const STDOUT: i64 = 1;
export const STDERR: i64 = 2;

/**
 * Whether what is written to a stream may have colours: it is a terminal and `NO_COLOR` is empty or not set.
 * @example
 * ```ts
 * const mark = supportsColor() ? style.red("x") : "x";
 * console.log(mark.includes("x")); // true
 * ```
 */
export function supportsColor(stream: "stdout" | "stderr" = "stdout"): boolean {
  if ((environment().get("NO_COLOR") ?? "") !== "" || environment().get("TERM") === "dumb") {
    return false;
  }
  return terminalIs(stream === "stderr" ? STDERR : STDOUT);
}

/** The text between two codes of ECMA-48. A style inside of it that ends with the same code goes on after it. */
function styled(text: string, start: number, end: number): string {
  if (text === "" || !supportsColor()) {
    return text;
  }
  const [open, close] = [`\u001b[${start}m`, `\u001b[${end}m`];
  return `${open}${text.replaceAll(close, `${close}${open}`)}${close}`;
}

const USUAL_WEIGHT = 22;
const USUAL_COLOR = 39;

/**
 * Colours and weights for the texts of a terminal.
 * @example
 * ```ts
 * console.log(style.green("done"));
 * ```
 */
export const style = {
  bold: (text: string): string => styled(text, 1, USUAL_WEIGHT),
  dim: (text: string): string => styled(text, 2, USUAL_WEIGHT),
  italic: (text: string): string => styled(text, 3, 23),
  underline: (text: string): string => styled(text, 4, 24),
  red: (text: string): string => styled(text, 31, USUAL_COLOR),
  green: (text: string): string => styled(text, 32, USUAL_COLOR),
  yellow: (text: string): string => styled(text, 33, USUAL_COLOR),
  blue: (text: string): string => styled(text, 34, USUAL_COLOR),
  magenta: (text: string): string => styled(text, 35, USUAL_COLOR),
  cyan: (text: string): string => styled(text, 36, USUAL_COLOR),
  gray: (text: string): string => styled(text, 90, USUAL_COLOR),
};
