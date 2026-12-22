// A literal type widens in a `let` only when the expression writes the literal.
type Colour = "red" | "blue";
declare const colour: Colour;
declare const maybe: Colour | undefined;
declare function load(): Promise<Colour>;
declare const options: { colour?: Colour } | undefined;
declare function box<T>(value: T): { value: T };
declare function paint(colour: Colour): void;
export async function main(): Promise<void> {
  let loaded = await load();
  paint(loaded);
  let fallback = maybe ?? colour;
  paint(fallback);
  let written = maybe ?? "green";
  paint(written);
  let sure = maybe!;
  paint(sure);
  let read = options?.colour ?? colour;
  paint(read);
  let direct = await "red";
  paint(direct);
  let checked = "red" satisfies Colour;
  paint(checked);
  const boxed = box(colour);
  paint(boxed.value);
  const loose = box("red");
  paint(loose.value);
  let last = (paint(colour), colour);
  paint(last);
}
