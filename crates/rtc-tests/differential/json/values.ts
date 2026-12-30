// `JSON.parse` and `JSON.stringify`: escapes, numbers, spaces, `toJSON`, revivers, replacers and the texts refused.

interface Item {
  id: number;
  tags?: string[];
  at?: Date;
  note: string | null;
}

const TEXTS = [
  '{"a":[1,2.50,-0,1e3,1E-7],"b":{"c":null,"d":true}}',
  '["\\u00e9\\ud83d\\ude00\\n\\/\\"","\u2028"]',
  " [ ] ",
  '{"2":1,"b":2,"1":3,"b":4}',
  "12345678901234567890",
  '"\\ud800"',
];
const WRONG = ["", "{", "[1,]", "01", "'a'", "nul", '{"a" 1}', "[1] 2", '"\t"', "+1", ".5", "1.", '"\\x"', "\u00a01"];

function refused(text: string): boolean {
  try {
    JSON.parse(text);
    return false;
  } catch (error) {
    return error instanceof SyntaxError;
  }
}

export function run(): string {
  const lines = TEXTS.map((text) => JSON.stringify(JSON.parse(text)));
  lines.push(WRONG.map(refused).map(Number).join(""));
  const items: Item[] = [
    { id: 1, tags: ["a", "b"], at: new Date(0), note: null },
    { id: 2.5, tags: [], note: 'say "hi"\\' },
  ];
  lines.push(JSON.stringify(items), JSON.stringify(items, null, 2), JSON.stringify(items, ["id", "note"], "\t"));
  lines.push(JSON.stringify(items, (key, value) => typeof value === "number" ? value * 2 : key === "tags" ? null : value));
  lines.push(JSON.stringify([NaN, Infinity, -0, 1e21, 0.1 + 0.2, undefined, () => 1]));
  lines.push(JSON.stringify("\u0000\u001f\u007f\u2028\ud800 é 😀"), JSON.stringify({ a: undefined, b: 1 }));
  lines.push(JSON.stringify(new Map([[1, 2]])), JSON.stringify({ toJSON: (key: string) => `key ${key}` }));
  const revived: unknown = JSON.parse(
    '{"a":1,"b":[2,{"c":3}],"d":"x"}',
    (key, value) => typeof value === "number" ? value + 1 : key === "d" ? undefined : value,
  );
  lines.push(JSON.stringify(revived), JSON.stringify(JSON.stringify({ deep: "text" })));
  return lines.join("\n");
}

console.log(run());
