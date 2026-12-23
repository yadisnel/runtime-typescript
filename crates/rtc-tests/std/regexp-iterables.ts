// A match where an iterable of texts, or an object with one, is asked for: its groups are texts there (JD-057), and it is
// a `TypeError` that one took no part. An array that says that a text may be missing keeps what it has.
function textOf(run: () => string): string {
  try {
    return run();
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "another error";
  }
}

function each(texts: Iterable<string>): string {
  let all = "";
  for (const text of texts) {
    all += text;
  }
  return all;
}

function uses(match: RegExpExecArray): string {
  const given = [
    textOf(() => Array.from(match).join()),
    textOf(() => `${new Set(match).size}`),
    textOf(() => each(match)),
    textOf(() => {
      const [whole, ...groups] = match;
      return `${whole}:${groups.join()}`;
    }),
    textOf(() => {
      const held = { texts: match };
      const read: { texts: string[] } = held;
      return read.texts.join();
    }),
    textOf(() => `${[...match.values()].length}`),
    textOf(() => `${[...match[Symbol.iterator]()].length}`),
    textOf(() => {
      let all = "";
      for (const [at, text] of match.entries()) {
        all += `${at}${text}`;
      }
      return all;
    }),
    `${[...match.keys()].join()} ${match.at(1) === undefined} ${match.indexOf("b")} ${match.includes("a")}`,
  ];
  return given.join(" | ");
}

export function run(): string {
  const whole = /(a)(b)/.exec("ab");
  const partial = /(a)|(b)/.exec("b");
  if (whole === null || partial === null) {
    return "no match";
  }
  const lists: string[][] = [..."ab".matchAll(/(a)(b)/g)];
  const missing: (string | undefined)[] = ["a", undefined];
  const out = [
    uses(whole),
    uses(partial),
    lists.map((list) => list.join("+")).join(),
    textOf(() => {
      const none: string[][] = [..."b".matchAll(/(a)|(b)/g)];
      return `${none.length}`;
    }),
    `${[...missing.values()].length} ${[...missing.entries()].length}`,
  ];
  return out.join("\n");
}
