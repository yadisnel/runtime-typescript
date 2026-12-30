import { type Formattable, StringBuilder, textOf } from "./builder.ts";
import { debugText } from "./debug.ts";
import { keysOf, shownOf } from "./native.ts";
import {
  DEBUG,
  digitsOf,
  EXPONENT,
  pointsOf,
  RADIXES,
  RADIX_KINDS,
  type Spec,
  specOf,
  templateError,
} from "./spec.ts";

function isNegative(value: number | i64 | u64 | bigint): boolean {
  return typeof value === "bigint" ? value < 0n : Number(value) < 0;
}

/** `value` in the radix of `kind`, without its sign. An integer keeps all its digits. */
function inRadix(value: number | i64 | u64 | bigint, kind: string): string {
  const radix = RADIXES[RADIX_KINDS.indexOf(kind)] ?? 10;
  const text = `${value}`;
  const isInteger = typeof value === "bigint" || digitsOf(text.replace("-", "")) >= 0;
  const digits = isInteger ? BigInt(text).toString(radix) : Number(value).toString(radix);
  const magnitude = digits.replace("-", "");
  return kind === "X" ? magnitude.toUpperCase() : magnitude;
}

/** The digits of a number, without its sign. */
function digits(value: number | i64 | u64 | bigint, spec: Spec): string {
  if (spec.kind === EXPONENT) {
    const places = spec.precision < 0 ? undefined : spec.precision;
    return Number(value)
      .toExponential(places)
      .replace("-", isNegative(value) ? "" : "-")
      .replace("e+", "e");
  }
  if (spec.kind !== "") {
    return inRadix(value, spec.kind);
  }
  const text = spec.precision < 0 || typeof value === "bigint"
    ? `${value}`
    : Number(value).toFixed(spec.precision);
  return text.replace("-", "");
}

/** `text` with what fills its width around it. */
function padded(text: string, spec: Spec, align: string): string {
  const missing = spec.width - pointsOf(text).length;
  if (missing <= 0) {
    return text;
  }
  const before = align === "<" ? 0 : align === ">" ? missing : Math.floor(missing / 2);
  return spec.fill.repeat(before) + text + spec.fill.repeat(missing - before);
}

function numberText(value: number | i64 | u64 | bigint, spec: Spec): string {
  const sign = isNegative(value) ? "-" : spec.plus ? "+" : "";
  const isRadix = spec.kind !== "" && RADIX_KINDS.includes(spec.kind);
  const start = sign + (isRadix && spec.prefix ? `0${spec.kind.toLowerCase()}` : "");
  const text = digits(value, spec);
  const isFinite = typeof value === "bigint" || Number.isFinite(value);
  if (spec.zeros && isFinite) {
    return start + text.padStart(spec.width - start.length, "0");
  }
  return padded(start + text, spec, spec.align === "" ? ">" : spec.align);
}

/**
 * The text of `value` by the specifiers of a placeholder, which are those of `Spec`. The compiler calls this function,
 * `fieldOf` and `appendTo` for a template that it reads.
 */
function fitted(
  value: Formattable,
  fill: string,
  align: string,
  plus: boolean,
  prefix: boolean,
  zeros: boolean,
  width: number,
  precision: number,
  kind: string,
): string {
  return formatted(value, { fill, align, plus, prefix, zeros, width, precision, kind });
}

/** The text of `value` by the specifiers `spec`. */
function formatted(value: Formattable, spec: Spec): string {
  if ((typeof value === "number" || typeof value === "bigint") && spec.kind !== DEBUG) {
    return numberText(value, spec);
  }
  if (spec.kind !== "" && spec.kind !== DEBUG) {
    throw templateError(`'${spec.kind}' is for a number`);
  }
  const text = spec.kind === DEBUG ? debugText(value) : textOf(value);
  const kept = spec.precision < 0 ? text : pointsOf(text).slice(0, spec.precision).join("");
  return padded(kept, spec, spec.align === "" ? "<" : spec.align);
}

/** The field `name` of the last argument. */
function fieldOf(last: Formattable, name: string): Formattable {
  const place = typeof last === "object" && last !== null ? keysOf(last).indexOf(name) : -1;
  if (place < 0 || typeof last !== "object" || last === null) {
    throw templateError(`no argument has the field '${name}'`);
  }
  return shownOf<object, Formattable>(last)[place];
}

function argumentAt(args: readonly Formattable[], place: number): Formattable {
  if (place >= args.length) {
    throw templateError(`the template asks for the argument ${place} and there are ${args.length}`);
  }
  return args[place];
}

function appendTo(out: StringBuilder, text: string): void {
  out.append(text);
}

/** Where the next `{` or `}` is from `from` on, or the end. */
function braceFrom(template: string, from: number): number {
  let at = from;
  while (at < template.length && template[at] !== "{" && template[at] !== "}") {
    at += 1;
  }
  return at;
}

function write(out: StringBuilder, template: string, args: readonly Formattable[]): void {
  let next = 0;
  let from = 0;
  while (from < template.length) {
    const at = braceFrom(template, from);
    out.append(template.slice(from, at));
    if (at < template.length && template[at] === template[at + 1]) {
      out.append(template.slice(at, at + 1));
      from = at + 2;
      continue;
    }
    if (at === template.length) {
      return;
    }
    const end = template.indexOf("}", at);
    if (template[at] === "}" || end < 0) {
      throw templateError(`the brace at ${at} has no pair`);
    }
    const inside = template.slice(at + 1, end);
    const colon = inside.indexOf(":");
    const name = colon < 0 ? inside : inside.slice(0, colon);
    const place = digitsOf(name);
    const value = name === ""
      ? argumentAt(args, next)
      : place < 0
      ? fieldOf(args[args.length - 1], name)
      : argumentAt(args, place);
    next += name === "" ? 1 : 0;
    const { fill, align, plus, prefix, zeros, width, precision, kind } = specOf(
      colon < 0 ? "" : inside.slice(colon + 1),
    );
    appendTo(out, fitted(value, fill, align, plus, prefix, zeros, width, precision, kind));
    from = end + 1;
  }
}

/**
 * `template` with each placeholder in the text of its argument.
 * @example
 * ```ts
 * console.log(format("{} of {}", 2, 5)); // 2 of 5
 * ```
 */
export function format(template: string, ...args: Formattable[]): string {
  const out = new StringBuilder();
  write(out, template, args);
  return out.toString();
}

/**
 * Appends to `out` what `format` gives.
 * @example
 * ```ts
 * const out = new StringBuilder();
 * formatTo(out, "{}: {}", "page", 3);
 * console.log(out.toString()); // page: 3
 * ```
 */
export function formatTo(out: StringBuilder, template: string, ...args: Formattable[]): void {
  write(out, template, args);
}
