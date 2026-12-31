// `String.raw` called as any other function, with an object that has the texts.
const template = { raw: ["a", "c", "e"] };

export function run(): string {
  const places = { raw: { length: 2, 0: "x", 1: "y" } };
  return [
    String.raw(template, "b", "d", "f"),
    String.raw(template, 1),
    String.raw(template),
    String.raw({ raw: [] }, 1, 2),
    String.raw({ raw: { length: 0 } }, 1),
    String.raw({ raw: { length: -1 } }),
    String.raw(places, null, undefined),
    String.raw(template, undefined, true),
    String.raw`one\n${2}`,
  ].join("|");
}
