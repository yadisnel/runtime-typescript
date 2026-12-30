// Versions (Semantic Versioning 2.0.0) and requirements, with the rules of `crates/rt-pkg/src/version.rs` and `range.rs`.

/** A version in its parts. The numbers stay as texts, because they may not fit in a `number`. */
export interface Version {
  readonly numbers: readonly string[];
  readonly pre: readonly string[];
  readonly text: string;
}

const NUMBER = /^(0|[1-9][0-9]*)$/;
const DIGITS = /^[0-9]+$/;
const LABEL = /^[0-9A-Za-z-]+$/;
const NUMBERS = 3;
/** The largest number of a version, as `rt` reads it. */
const LARGEST = "18446744073709551615";
const LONGEST_VERSION = 128;
const LONGEST_REQUIREMENT = 256;

function compareNumbers(a: string, b: string): number {
  if (a.length !== b.length) {
    return a.length < b.length ? -1 : 1;
  }
  return a === b ? 0 : a < b ? -1 : 1;
}

function isNumber(text: string): boolean {
  return NUMBER.test(text) && compareNumbers(text, LARGEST) <= 0;
}

function isLabel(text: string): boolean {
  return LABEL.test(text) && (!DIGITS.test(text) || isNumber(text));
}

/** The text before the first `sign` and the one after it, which is null when the sign is not there. */
function cut(text: string, sign: string): [string, string | null] {
  const at = text.indexOf(sign);
  return at < 0 ? [text, null] : [text.slice(0, at), text.slice(at + 1)];
}

/** The version of a text; null when it is none. */
export function parseVersion(text: string): Version | null {
  const [rest, build] = cut(text, "+");
  const [core, label] = cut(rest, "-");
  const numbers = core.split(".");
  const pre = label === null ? [] : label.split(".");
  const isRight =
    text.length <= LONGEST_VERSION &&
    numbers.length === NUMBERS &&
    numbers.every(isNumber) &&
    pre.every(isLabel) &&
    (build === null || build.split(".").every((part) => LABEL.test(part)));
  return isRight ? { numbers, pre, text } : null;
}

function comparePart(a: string, b: string): number {
  const [isNumberA, isNumberB] = [DIGITS.test(a), DIGITS.test(b)];
  if (isNumberA && isNumberB) {
    return compareNumbers(a, b);
  }
  if (isNumberA !== isNumberB) {
    return isNumberA ? -1 : 1;
  }
  return a === b ? 0 : a < b ? -1 : 1;
}

/** Below zero when `a` goes before `b`. What follows `+` does not count. */
export function compareVersions(a: Version, b: Version): number {
  for (const [at, number] of a.numbers.entries()) {
    const order = compareNumbers(number, b.numbers[at] ?? "0");
    if (order !== 0) {
      return order;
    }
  }
  if (a.pre.length === 0 || b.pre.length === 0) {
    return b.pre.length - a.pre.length;
  }
  for (const [at, part] of a.pre.entries()) {
    const other = b.pre[at];
    if (other === undefined) {
      return 1;
    }
    const order = comparePart(part, other);
    if (order !== 0) {
      return order;
    }
  }
  return a.pre.length - b.pre.length;
}

/** The version without what follows `+`: two versions with the same one are the same. */
export function identityOf(version: Version): string {
  return cut(version.text, "+")[0];
}

/** The highest version of a list; one with a label only when there is no other. Null for an empty list. */
export function highest(texts: readonly string[]): string | null {
  const versions = texts.map(parseVersion).filter((version) => version !== null);
  const whole = versions.filter(({ pre }) => pre.length === 0);
  const sorted = (whole.length > 0 ? whole : versions).toSorted(compareVersions);
  return sorted.at(-1)?.text ?? null;
}

const WILD: readonly string[] = ["x", "X", "*"];
const OPERATOR = /^(>=|<=|>|<|=|\^|~)\s*/;

/** Whether a text is a version whose last numbers may be missing: `1.4`, `1.x`, `*`. */
function isPartial(text: string): boolean {
  const parts = text.split(".");
  const open = parts.findIndex((part) => WILD.includes(part));
  const given = open < 0 ? parts : parts.slice(0, open);
  const rest = open < 0 ? [] : parts.slice(open);
  return parts.length <= NUMBERS &&
    given.every(isNumber) &&
    rest.every((part) => WILD.includes(part));
}

function isComparisonList(text: string): boolean {
  let rest = text.trim();
  if (rest === "") {
    return false;
  }
  while (rest !== "") {
    rest = rest.replace(OPERATOR, "");
    const [version = ""] = rest.split(/\s/, 1);
    if (parseVersion(version) === null && !isPartial(version)) {
      return false;
    }
    rest = rest.slice(version.length).trimStart();
  }
  return true;
}

/** Whether a text is a requirement that `rt` reads (059, "dependency spec"). */
export function isRequirement(text: string): boolean {
  return text.length <= LONGEST_REQUIREMENT && text.split("||").every(isComparisonList);
}
