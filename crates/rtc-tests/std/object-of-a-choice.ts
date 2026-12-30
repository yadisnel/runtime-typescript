// The two objects of a choice have different fields, and a function that takes any value gets one of them.

function documentOf(status: number, detail: string): string {
  const about = { type: "about:blank", title: `status ${status}`, status };
  return JSON.stringify(detail === "" ? about : { ...about, detail });
}

function shown(isLong: boolean): string {
  const short = { one: 1 };
  const value = isLong ? { ...short, two: "2", three: true } : short;
  return JSON.stringify(value);
}

export function run(): string {
  return [documentOf(404, ""), documentOf(400, "wrong"), shown(false), shown(true)].join("\n");
}
