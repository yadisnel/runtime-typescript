// What `replace`, `split` and the state of an expression do in their less usual forms.

const DATE = /(?<year>\d{4})-(?<month>\d\d)-(?<day>\d\d)/g;

export function run(): string {
  const text = "from 2024-02-29 to 2025-12-31";
  const lines = [
    text.replace(DATE, "$<day>/$<month>/$<year>"),
    text.replace(DATE, "[$&|$1|$04|$$|$9]"),
    text.replace(/to/, "<$`|$'>"),
    text.replaceAll(DATE, (found, year: string, _month: string, _day: string, at: number) => `${found.length}@${at}:${year}`),
    "aaa".replace(/a*?/g, "-"),
    "aXbXc".replaceAll("X", "$&$&"),
    "abc".replace(/(z)?b/, (_found, none: string | undefined) => String(none)),
    JSON.stringify("a1b22c".split(/(\d+)/)),
    JSON.stringify("a1b22c".split(/\d+/, 2)),
    JSON.stringify("abc".split(/(?:)/)),
    JSON.stringify("".split(/x/)),
    JSON.stringify("".split(/(?:)/u)),
    JSON.stringify("😀a".split(/(?:)/u)),
    JSON.stringify("a\nb\r\nc".match(/^.$/gm)),
    JSON.stringify("Ünï çode".match(/\p{L}+/gu)),
    JSON.stringify("aBc".replace(/b/i, (found) => found.toLowerCase() + found)),
    JSON.stringify(/(?<=\$)\d+(?!\d|%)/.exec("5% $30% $42")?.[0]),
    JSON.stringify("x=1;y=2".match(/(\w)=(\d)/)),
  ];
  const sticky = /a./y;
  lines.push(`${sticky.test("abac")} ${sticky.lastIndex} ${sticky.test("abac")} ${sticky.lastIndex} ${sticky.test("abac")} ${sticky.lastIndex}`);
  const places = /b/dg.exec("abb");
  lines.push(JSON.stringify(places?.indices?.[0]), `${/a/gimsuy.flags} ${new RegExp("/", "g").source} ${String(new RegExp(""))}`);
  lines.push(`${"abcb".search(/b/g)} ${"abc".search(/z/)} ${"a.b".split(".").length} ${/[\b]/.test("\b")} ${/\cJ/.test("\n")}`);
  const repeated = /(?:(a)|b)*/.exec("ab");
  lines.push(`${repeated?.[0]} ${repeated?.[1]} ${repeated?.length}`);
  return lines.join("\n");
}

console.log(run());
