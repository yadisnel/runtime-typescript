/** A value with a part of each type that JSON does not have. */
export interface Sample {
  none: number;
  least: number;
  count: i64;
  near: i64;
  at: Date;
  gone: Date | null;
  size: number | "auto";
  tags: Map<string, i64>;
  days: Set<Date>;
  list: (u64 | undefined)[];
  shape: { kind: "day"; on: Date } | { kind: "box"; side: i32 };
  site: URL;
  bytes: Uint8Array;
  missing?: Date;
  next?: Sample | undefined;
}

export function sample(next?: Sample): Sample {
  return {
    none: NaN,
    least: -0,
    count: 9007199254740993,
    near: 7,
    at: new Date(5),
    gone: next === undefined ? null : new Date(6),
    size: next === undefined ? "auto" : Infinity,
    tags: new Map([["one", 1]]),
    days: new Set([new Date(8)]),
    list: [1, undefined],
    shape: next === undefined ? { kind: "box", side: 2 } : { kind: "day", on: new Date(9) },
    site: new URL("https://a.example/b?c=1"),
    bytes: new Uint8Array([0, 255]),
    next,
  };
}

/** What a sample has, with what only a value of the right type can say. */
export function shown(one: Sample): string {
  const parts = [
    String(one.none),
    Object.is(one.least, -0) ? "-0" : "0",
    String(one.count + 1),
    String(one.near + 1),
    String(one.at.getTime()),
    one.gone === null ? "null" : String(one.gone.getTime()),
    String(one.size),
    [...one.tags].map(([name, count]) => `${name}=${count + 1}`).join(),
    [...one.days].map((day) => day.getTime()).join(),
    one.list.map((item) => item === undefined ? "none" : String(item + 1)).join(),
    one.shape.kind === "day" ? `day ${one.shape.on.getTime()}` : `box ${one.shape.side}`,
    one.site.pathname,
    one.bytes.join(),
    one.missing === undefined ? "missing" : "there",
  ];
  const text = parts.join(" ");
  return one.next === undefined ? text : `${text} | ${shown(one.next)}`;
}
