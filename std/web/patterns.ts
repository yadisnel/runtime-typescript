// The patterns of the routes that a program writes, such as `/users/:id`, and their decision tree, which is the one
// that `router.ts` walks. `crates/rtc-resolve/src/patterns.rs` checks with the same rules those that the compiler
// knows.
import { elementAt } from "../lang/native.ts";
import type { Place } from "./router.ts";

const NONE = -1;
const PARAMETER = ":";
const REST = "*";
/** What a pattern may not have: a path ends at the first two, and its segments are decoded before the search. */
const REFUSED = ["?", "#", "%"];
/** The first segments of the addresses that the runtime answers. */
const RESERVED = ["_rt", "_a"];
const LAST_ASCII = "\x7f";

function wrong(code: string, message: string): TypeError {
  const error = new TypeError(message);
  error.code = code;
  return error;
}

function isDigit(char: string): boolean {
  return char >= "0" && char <= "9";
}

function isOfName(char: string): boolean {
  const lower = char.toLowerCase();
  return lower >= "a" && lower <= "z" ||
    isDigit(char) ||
    char === "_" ||
    char === "$" ||
    char > LAST_ASCII;
}

function isName(text: string): boolean {
  const chars = [...text];
  const [first] = chars;
  return first !== undefined && !isDigit(first) && chars.every(isOfName);
}

/** What is wrong with `segment`, if anything is. */
function problemOf(segment: string, isLast: boolean): string | undefined {
  if (segment === "") {
    return "it has an empty segment";
  }
  if (segment === "." || segment === "..") {
    return `no path has the segment '${segment}'`;
  }
  const mark = segment.slice(0, 1);
  if (mark === PARAMETER || mark === REST) {
    if (!isName(segment.slice(1))) {
      return `'${segment}' has no name of a parameter`;
    }
    return mark === REST && !isLast ? `'${segment}' is not at the end` : undefined;
  }
  return segment.includes(PARAMETER) || segment.includes(REST)
    ? `the parameter in '${segment}' is not a whole segment`
    : undefined;
}

function segmentsIn(pattern: string): string[] {
  return pattern === "/" ? [] : pattern.slice(1).split("/");
}

/** What is wrong with `pattern`, if anything is. */
function problemIn(pattern: string): string | undefined {
  if (!pattern.startsWith("/")) {
    return "it does not begin with '/'";
  }
  const refused = REFUSED.find((char) => pattern.includes(char));
  if (refused !== undefined) {
    return `it has '${refused}'`;
  }
  const segments = segmentsIn(pattern);
  const names = new Set<string>();
  for (const [place, segment] of segments.entries()) {
    const problem = problemOf(segment, place === segments.length - 1);
    if (problem !== undefined) {
      return problem;
    }
    if (segment.startsWith(PARAMETER) || segment.startsWith(REST)) {
      const name = segment.slice(1);
      if (names.has(name)) {
        return `it has the parameter '${name}' twice`;
      }
      names.add(name);
    }
  }
  const [first = ""] = segments;
  return RESERVED.includes(first) ? `the runtime answers the paths under '/${first}/'` : undefined;
}

/** The names of the parameters of `pattern`; that of a catch-all begins with `*`. A wrong pattern is an error. */
export function namesIn(pattern: string): string[] {
  const problem = problemIn(pattern);
  if (problem !== undefined) {
    throw wrong("ERR_ROUTE_PATTERN", `'${pattern}' is not the pattern of a route: ${problem}`);
  }
  const parameters = segmentsIn(pattern).filter((segment) =>
    segment.startsWith(PARAMETER) || segment.startsWith(REST));
  return parameters.map((segment) => segment.startsWith(PARAMETER) ? segment.slice(1) : segment);
}

/** A place of the tree while it is made. */
class Growing {
  route: number = NONE;
  rest: number = NONE;
  parameter: Growing | undefined = undefined;
  readonly fixed = new Map<string, Growing>();

  /** The place after `segment`, a new one when nothing had it. */
  after(segment: string): Growing {
    if (segment.startsWith(PARAMETER)) {
      this.parameter ??= new Growing();
      return this.parameter;
    }
    const known = this.fixed.get(segment);
    if (known !== undefined) {
      return known;
    }
    const next = new Growing();
    this.fixed.set(segment, next);
    return next;
  }
}

/** Adds the route number `route` to the tree of `root`, and gives the number of the one that is the same, or -1. */
function add(root: Growing, pattern: string, route: number): number {
  let place = root;
  for (const segment of segmentsIn(pattern)) {
    if (segment.startsWith(REST)) {
      const before = place.rest;
      place.rest = before === NONE ? route : before;
      return before;
    }
    place = place.after(segment);
  }
  const { route: known } = place;
  place.route = known === NONE ? route : known;
  return known;
}

/** The places of `root` and of what comes after it, the root first. */
function flat(root: Growing): Place[] {
  const all = [root];
  const places: Place[] = [];
  const numberOf = (next: Growing): number => all.push(next) - 1;
  // Each place adds those after it.
  for (const { route, rest, parameter, fixed } of all) {
    // The names are different, so none of them is equal to another.
    const sorted = [...fixed].sort(([one], [other]) => one < other ? -1 : 1);
    places.push({
      route,
      fixed: sorted.map(([name]) => name),
      after: sorted.map(([, next]) => numberOf(next)),
      parameter: parameter === undefined ? NONE : numberOf(parameter),
      rest,
      scope: 0,
    });
  }
  return places;
}

/** The decision tree of `patterns`, which `namesIn` has read. Two of the same paths are an error. */
export function treeOf(patterns: readonly string[]): Place[] {
  const root = new Growing();
  for (const [route, pattern] of patterns.entries()) {
    const same = add(root, pattern, route);
    if (same !== NONE) {
      const first = elementAt(patterns, same);
      throw wrong("ERR_ROUTE_DUPLICATE", `'${first}' and '${pattern}' are the same route`);
    }
  }
  return flat(root);
}
