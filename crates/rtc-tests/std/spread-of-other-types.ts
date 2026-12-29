// A spread of an object that TypeScript takes for one of a type that says something else of an optional property.
interface Extra {
  aud?: string[] | number[];
  id?: number;
}

interface Named {
  name: string;
}

interface Claims extends Named {
  aud?: string | string[];
}

interface Marked extends Named {
  id?: string;
}

function text(extra: Named & Extra): string {
  try {
    return JSON.stringify({ sub: "7", ...extra });
  } catch (error) {
    return error instanceof TypeError ? "a TypeError" : "another error";
  }
}

export function run(): string {
  const good: Claims = { name: "a", aud: ["b"] };
  const bad: Claims = { name: "a", aud: "b" };
  const marked: Marked = { name: "a", id: "c" };
  const hidden: Named[] = [good, bad, marked, { name: "a" }];
  const own: string[] = [text({ name: "a", aud: [1] }), text({ name: "a", id: 2 })];
  return [...own, ...hidden.map((one) => text(one))].join("\n");
}
