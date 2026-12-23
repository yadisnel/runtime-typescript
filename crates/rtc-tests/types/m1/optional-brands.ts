// A primitive or a list with optional members takes the plain values: the brands of `rt:validate` are of this form.

type Min<N extends number> = { readonly __min?: N };
type Max<N extends number> = { readonly __max?: N };
type MinLength<N extends number> = { readonly __minLength?: N };
type Email = string & { readonly __format?: "email" };
type Trim = { readonly __trim?: true };

interface Person {
  email: Email;
  age: number & Min<18> & Max<150>;
  tags: string[] & MinLength<1>;
  nick?: string & Trim & MinLength<2>;
  level: (number & Min<1>) | null;
}

const age: number & Min<18> = 3;
const email: Email = "ana@example.com";

export const person: Person = { email, age, tags: ["a"], level: 5 };

export function plain(from: Person): [string, number, string[], string | undefined, number | null] {
  return [from.email, from.age, from.tags, from.nick, from.level];
}

export function used(from: Person): number {
  return from.email.length + from.age * 2 + from.tags.length + (from.level ?? 0);
}

export const wrong: Person = { email: 3, age: "4", tags: [5], level: "6" };
export const other: number & Min<18> = email;
