// The names that `NonNullable` leaves keep the order they are written in.

type Maybe = "fifth" | "third" | undefined | "first" | "second" | null;

interface Source {
  tail: number;
  head?: number;
  body: number;
}

type Kept = NonNullable<{ [K in keyof Source]: K }[keyof Source]>;

function copied(ranks: Record<NonNullable<Maybe>, number>): string {
  return JSON.stringify({ ...ranks });
}

function named(parts: Record<Kept, string>): string {
  return JSON.stringify({ ...parts });
}

export function run(): string {
  return [
    copied({ fifth: 5, third: 3, first: 1, second: 2 }),
    named({ tail: "t", head: "h", body: "b" }),
  ].join("\n");
}
