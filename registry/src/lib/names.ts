// The names of the scopes and of the packages (061, "Edge cases").

/** The scope that the paths have for a package without one, which this registry does not take. */
export const NO_SCOPE = "_";

const WORD = /^[a-z][a-z0-9-]*$/;
const LONGEST_NAME = 64;
/** The scopes of rt. */
const RESERVED: readonly string[] = ["rt", "std"];
const RESERVED_START = "rt-";

/** The signs that look like others, by what they look like. A pair goes before the signs that it has. */
const LOOKS: readonly (readonly [string, string])[] = [
  ["rn", "m"],
  ["vv", "w"],
  ["cl", "d"],
  ["0", "o"],
  ["1", "l"],
  ["i", "l"],
  ["5", "s"],
];

/** Whether a text can be the name of a scope, or of a package without its scope. */
export function isWord(text: string): boolean {
  return text.length <= LONGEST_NAME && WORD.test(text);
}

/** What a name looks like: two names with the same one could be taken one for the other. */
export function skeleton(name: string): string {
  let seen = name.replaceAll("-", "");
  for (const [sign, look] of LOOKS) {
    seen = seen.replaceAll(sign, look);
  }
  return seen;
}

/** Whether a scope is kept for rt, also when it only looks like one that is. */
export function isReserved(scope: string): boolean {
  return scope.startsWith(RESERVED_START) ||
    RESERVED.some((one) => skeleton(one) === skeleton(scope));
}

/** The whole name of a package. */
export function fullName(scope: string, name: string): string {
  return `@${scope}/${name}`;
}

/** The scope and the name of a whole name; null for a text that is not one with a scope. */
export function partsOf(text: string): { scope: string; name: string } | null {
  const [first = "", name = "", ...rest] = text.split("/");
  const scope = first.slice(1);
  const isName = first.startsWith("@") && rest.length === 0 && isWord(scope) && isWord(name);
  return isName ? { scope, name } : null;
}
