// The stand-in of the functions of the compiler and of the runtime that `rt:json` takes from `std/lang/` (020 FR-003).

export function elementAt<T>(values: readonly T[], place: number): T {
  return values[place] as T;
}

export function jsonObject(keys: string[], values: unknown[], made: unknown[]): void {
  made.push(Object.fromEntries(keys.map((key, index) => [key, values[index]])));
}

/** `text` with a line for each entry. Its keys stay in their order, which `JSON.parse` would change. */
export function jsonIndent(text: string, indent: string): string {
  let made = "";
  let level = 0;
  for (const [part] of text.matchAll(/"(?:[^"\\]|\\.)*"|\{\}|\[\]|[{}[\],:]|[^"{}[\],:]+/g)) {
    if (part === "{" || part === "[") {
      level += 1;
      made += `${part}\n${indent.repeat(level)}`;
    } else if (part === "}" || part === "]") {
      level -= 1;
      made += `\n${indent.repeat(level)}${part}`;
    } else if (part === ",") {
      made += `,\n${indent.repeat(level)}`;
    } else {
      made += part === ":" ? ": " : part;
    }
  }
  return made;
}
