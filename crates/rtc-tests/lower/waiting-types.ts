// A generic body with types that wait for its type parameters: each instantiation has its own.
type Named<T> = T extends string ? { text: T } : { other: T };
type Boxes<T extends readonly unknown[]> = { [K in keyof T]: { value: T[K] } };

function listed<T>(items: Named<T>[], more: Named<T>): Named<T>[] {
  const all: Named<T>[] = [...items];
  all.push(more);
  return all;
}

function counted<T extends readonly unknown[]>(boxes: Boxes<T>): number {
  const kept: Boxes<T> = boxes;
  return kept.length;
}

export function run(): string {
  const texts = listed<string>([{ text: "a" }], { text: "b" });
  const others = listed<number>([], { other: 7 });
  const count = counted<[number, string]>([{ value: 1 }, { value: "x" }]);
  return `${texts.map((one) => one.text).join("")} ${others[0]?.other} ${count}`;
}
