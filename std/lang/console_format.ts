// The texts of `console` (`contracts/language/api-globals.md`): those of `util.format` of Node and of its times.

import { Inspector, scalarText } from "./inspect.ts";

/** The levels that `%o` writes. */
const DETAILED_DEPTH = 4;
const SECOND = 1000;
const MINUTE = 60 * SECOND;
const HOUR = 60 * MINUTE;

/** `1.234ms`, `1.234s`, `1:02.345 (m:ss.mmm)` or `1:02:03.456 (h:mm:ss.mmm)`. */
export function duration(time: number): string {
  if (time < SECOND) {
    return `${Number(time.toFixed(3))}ms`;
  }
  if (time < MINUTE) {
    return `${(time / SECOND).toFixed(3)}s`;
  }
  const minutes = Math.floor(time / MINUTE) % 60;
  const seconds = ((time % MINUTE) / SECOND).toFixed(3).padStart(6, "0");
  return time < HOUR
    ? `${minutes}:${seconds} (m:ss.mmm)`
    : `${Math.floor(time / HOUR)}:${padded(minutes)}:${seconds} (h:mm:ss.mmm)`;
}

function padded(value: number): string {
  return `${value}`.padStart(2, "0");
}

/** The text of the arguments of a call: the first one may say how the next ones are written. */
export function formatted(data: readonly unknown[]): string {
  const [first] = data;
  let used = 0;
  let text = "";
  if (typeof first === "string") {
    [text, used] = data.length === 1 ? [first, 1] : filled(first, data);
  }
  for (let at = used; at < data.length; at += 1) {
    const value = data[at];
    const part = typeof value === "string" ? value : new Inspector().text(value, 0);
    text = at === 0 ? part : `${text} ${part}`;
  }
  return text;
}

/** `format` with the arguments it asks for, and how many were used with it. */
function filled(format: string, data: readonly unknown[]): [string, number] {
  let text = "";
  let used = 1;
  let from = 0;
  for (
    let at = format.indexOf("%");
    at >= 0 && at + 1 < format.length;
    at = format.indexOf("%", at)
  ) {
    const letter = format.charAt(at + 1);
    if (letter === "%") {
      text += `${format.slice(from, at)}%`;
      from = at + 2;
    } else if (used < data.length && "sdifjoOc".includes(letter)) {
      text += format.slice(from, at) + written(letter, data[used]);
      used += 1;
      from = at + 2;
    }
    at += "sdifjoOc%".includes(letter) ? 2 : 1;
  }
  return [text + format.slice(from), used];
}

/** The text of a value for the letter after a `%`. */
function written(letter: string, value: unknown): string {
  switch (letter) {
    case "s":
      return typeof value === "string" ? value : plainText(value);
    case "d":
      return typeof value === "bigint" ? `${value}n` : scalarText(numberOf(value));
    case "i":
      return typeof value === "bigint"
        ? `${value}n`
        : scalarText(Number.parseInt(partText(value), 10));
    case "f":
      return typeof value === "symbol" ? "NaN" : scalarText(Number.parseFloat(partText(value)));
    case "j":
      return jsonOf(value);
    case "c":
      return "";
    default:
      return (letter === "o" ? new Inspector(DETAILED_DEPTH, true) : new Inspector()).text(
        value,
        0,
      );
  }
}

/** What `%s` writes for a value that is no text: an object in one level. */
function plainText(value: unknown): string {
  return new Inspector(0).text(value, 0);
}

function numberOf(value: unknown): number {
  return typeof value === "symbol" || typeof value === "object" && value !== null
    ? NaN
    : Number(value);
}

function partText(value: unknown): string {
  return typeof value === "symbol" || typeof value === "object" && value !== null
    ? ""
    : String(value);
}

/** The JSON of a value; `[Circular]` for one that holds itself. */
function jsonOf(value: unknown): string {
  if (value === undefined || typeof value === "function" || typeof value === "symbol") {
    return "undefined";
  }
  try {
    return JSON.stringify(value);
  } catch (error) {
    if (error instanceof TypeError && error.code === "ERR_JSON_CYCLE") {
      return "[Circular]";
    }
    throw error;
  }
}
