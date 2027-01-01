// The texts of a template as they are written, in a program that also shows lists of strings as lists of objects.
interface Box {
  readonly size: number;
}
interface Cup {
  readonly color: string;
}

function raw(texts: TemplateStringsArray, ...values: readonly number[]): string {
  return `${texts.raw.join("|")} ${texts.length} ${values.length}`;
}
function sizes(things: readonly (Box | Cup)[]): string {
  return things.map((thing) => "size" in thing ? thing.size : thing.color.length).join();
}
function grown(box: Box, cup: Cup): string {
  const things = [];
  things.push(box);
  things.push(cup);
  const first = sizes(things);
  things.push("text");
  return `${first} ${things.length}`;
}
export function run(): string {
  const names: string[] = ["a"];
  const things: (string | Box | Cup)[] = names;
  return `${raw`one\n${1}two`} ${things.length} ${grown({ size: 1 }, { color: "red" })}`;
}
