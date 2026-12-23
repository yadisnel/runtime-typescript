// A group that took no part in a match has no text (JD-057): a `string[]` has no room for it, and code that asks for a
// `string` never gets one.
function textOf(run: () => string): string {
  try {
    return run();
  } catch (error) {
    return error instanceof TypeError ? `TypeError ${error.message}` : "another error";
  }
}

function joined(texts: string[]): string {
  return texts.join("+");
}

export function run(): string {
  const whole = /(a)(b)/.exec("ab");
  const partial = /(a)|(b)/.exec("b");
  if (whole === null || partial === null) {
    return "no match";
  }
  const out: string[] = [];
  out.push(textOf(() => joined(whole)), textOf(() => joined(partial)));
  out.push(textOf(() => whole.map((part) => part.toUpperCase()).join("")));
  out.push(textOf(() => partial.map((part) => part.toUpperCase()).join("")));
  out.push(textOf(() => [...whole].join("-")), textOf(() => [...partial].join("-")));
  out.push(textOf(() => {
    let all = "";
    for (const part of partial) {
      all += part;
    }
    return all;
  }));
  const third = /(a)(x)?(b)?/.exec("a") ?? whole;
  out.push(textOf(() => joined(third)), textOf(() => third.slice(2).join("+")));
  out.push(textOf(() => {
    let all = "";
    third.forEach((part) => {
      if (all.length > 0) {
        all += part.toUpperCase();
      } else {
        all = part.toUpperCase();
      }
    });
    return all;
  }));
  const words: string[] = "one two".match(/\w+/g) ?? [];
  words.push("three");
  out.push(words.join(" "), `${partial[1]} ${partial[2]}`, partial.join("/"));
  const value: unknown = partial;
  out.push(`${Array.isArray(value) ? value.length : 0} ${Object.keys(partial).join()}`);
  const { 0: first, index, input = "none" } = whole;
  out.push(`${first} ${index} ${input}`);
  const { year = "?", month } = /(?<year>\d+)-(?<month>\d+)/.exec("2026-12")?.groups ?? {};
  out.push(`${year} ${month}`);
  return out.join("\n");
}
