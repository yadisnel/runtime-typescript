// The members of `String` that take a `RegExp` (`contracts/language/api-string.md`). A name that ends in `$r` is the member
// called with something that may be one, and a program without them does not have this module.

import type { Iterator } from "./iterator.ts";
import { stringReplace, stringSplit } from "./native.ts";
import { RegExp } from "./regexp.ts";
import { replace$f, replaceAll$f } from "./string.ts";

/** What gives the text that takes the place of a match, from the match, its groups, its place and the whole text. */
type Replacer = (match: string, ...rest: unknown[]) => string;

/** `pattern`, or the regular expression with that text. */
function patternOf(pattern: string | RegExp): RegExp {
  return typeof pattern === "string" ? new RegExp(pattern) : pattern;
}

export function replace$r(self: string, search: string | RegExp, replacement: string): string {
  return typeof search === "string"
    ? stringReplace(self, search, replacement, false)
    : search.replaced(self, replacement);
}

export function replace$r$f(self: string, search: string | RegExp, replacer: Replacer): string {
  return typeof search === "string"
    ? replace$f(self, search, replacer)
    : search.replacedBy(self, replacer);
}

/** `pattern`, which has to have the flag `g` for the member `name`. */
function everywhere(name: string, pattern: RegExp): RegExp {
  if (!pattern.global) {
    throw new TypeError(`${name} must be called with a global RegExp`);
  }
  return pattern;
}

export function replaceAll$r(self: string, search: string | RegExp, replacement: string): string {
  return typeof search === "string"
    ? stringReplace(self, search, replacement, true)
    : everywhere("replaceAll", search).replaced(self, replacement);
}

export function replaceAll$r$f(self: string, search: string | RegExp, replacer: Replacer): string {
  return typeof search === "string"
    ? replaceAll$f(self, search, replacer)
    : everywhere("replaceAll", search).replacedBy(self, replacer);
}

export function match(self: string, pattern: string | RegExp): RegExpMatchArray | null {
  return patternOf(pattern).matched(self);
}

export function matchAll(self: string, pattern: RegExp): Iterator<RegExpExecArray> {
  return everywhere("matchAll", pattern).allMatches(self);
}

export function search(self: string, pattern: string | RegExp): number {
  return patternOf(pattern).place(self);
}

export function split$r(self: string, separator: string | RegExp, limit?: number): string[] {
  const most = limit === undefined ? -1 : limit >>> 0;
  return typeof separator === "string"
    ? stringSplit(self, separator, most)
    : separator.pieces(self, most);
}
