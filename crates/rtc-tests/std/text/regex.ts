import { re, Regex, type RegexMatch } from "rt:text";

const DATE = re`(?<year>\d{4})-(?<month>\d\d)(?:-(?<day>\d\d))?`;

function shown<Groups>(found: RegexMatch<Groups> | null): string {
  return found === null ? "none" : `${found.index} "${found.text}" ${JSON.stringify(found.groups)}`;
}

/** What `of` gives for each match. */
function each<Groups>(all: Iterator<RegexMatch<Groups>>, of: (groups: Groups) => string): string {
  const given: string[] = [];
  for (let step = all.next(); !step.done; step = all.next()) {
    given.push(of(step.value.groups));
  }
  return given.join("+");
}

function dates(): string[] {
  const text = "from 2026-12-23 to 2027-01";
  const first = DATE.find(text);
  const day = first?.groups.day;
  const years = each(DATE.findAll(text), (groups) => groups.year);
  return [
    `${DATE.source} "${DATE.flags}"`,
    shown(first),
    shown(DATE.find(text, 6)),
    shown(DATE.find(text, -6)),
    shown(DATE.find(text, 99)),
    `${day?.length} ${years}`,
    `${DATE.captures(text)?.month} ${DATE.captures("x")}`,
  ];
}

function changed(): string[] {
  const swap = (found: RegexMatch<{ year: string; month: string }>) => `${found.groups.month}/${found.groups.year}`;
  const words = re`(?<first>[a-zñ])(\w*)/gi`;
  return [
    DATE.replace("2026-12 2027-01", "$<month>.$1"),
    DATE.replaceAll("2026-12 2027-01", "$<month>.$1"),
    DATE.replace("2026-12 2027-01", swap),
    DATE.replaceAll("on 2026-12 and 2027-01!", swap),
    words.replaceAll("El ñu 😀 come", (found) => found.groups.first.toUpperCase() + `[${found.index}]`),
    re`\b`.replaceAll("a b", "|"),
    re`\b`.replaceAll("a b", (found) => `<${found.index}>`),
  ];
}

function pieces(): string[] {
  return [
    re`\s*,\s*`.split("a , b,c").join("|"),
    re`\s*(,)(;)?\s*`.split("a , b,;c").join("|"),
    re`,`.split("a,b,c", 2).join("|"),
    re``.split("abc").join("|"),
    `${re`,`.split("").length} ${re``.split("").length}`,
  ];
}

/** Alternatives with one name, a slash that is no flag, a reference and a lookaround. */
function others(): string[] {
  const either = re`(?<n>\d+)px|(?<n>\d+)em`;
  return [
    each(either.findAll("12px 3em"), (groups) => groups.n),
    `${re`a/b`.test("a/b")} ${re`a/b/i`.test("A/B")} ${re`a`.test("b")}`,
    shown(re`(?<q>["']).*?\k<q>`.find(`it is "it's"`)),
    `${re`(?<=\$)\d+`.find("a 5 $42")?.text}`,
  ];
}

function thrown(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof SyntaxError || error instanceof RangeError ? `${error.code}: ${error.message}` : "other";
  }
}

function atRunTime(): string[] {
  const made = Regex.compile("(a+)(?<b>b)?", "i");
  const slow = Regex.compile("^(?:(a+)+\\1)+$b");
  return [
    `${made.flags} ${shown(made.find("xAAb"))}`,
    thrown(() => Regex.compile("(a")),
    thrown(() => Regex.compile("a", "gg")),
    thrown(() => slow.test("a".repeat(64))),
  ];
}

export function run(): string {
  return [...dates(), ...changed(), ...pieces(), ...others(), ...atRunTime()].join("\n");
}
