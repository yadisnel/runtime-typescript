// A rest parameter whose type is a tuple takes the elements of the tuple one by one.
declare function entry(...args: [string, number?]): void;
entry("a");
entry("a", 1);
entry();
entry("a", "b");
entry("a", 1, 2);
declare function row(first: boolean, ...args: [string, ...number[]]): void;
row(true, "a", 1, 2);
row(true);
row(true, "a", "b");
export function pair(...[name, count]: [string, number]): string {
  return name.repeat(count);
}
pair("a");
pair("a", 1);

// The parameters of a function infer a type parameter of rest.
declare function wrap<A extends unknown[]>(f: (...args: A) => void): (...args: A) => void;
declare function memo<A extends unknown[], R>(f: (...args: A) => Promise<R>, ttl: number): (...args: A) => Promise<R>;
const shout = wrap((text: string) => {
  text.toUpperCase();
});
shout("a");
shout(1);
shout();
const user = memo(async (id: number, _all?: boolean) => `user ${id}`, 1);
export const name: Promise<string> = user(1);
user("1");
user(1, true);
user(1, 2);
const every = wrap((first: string, ...rest: number[]) => {
  first.repeat(rest.length);
});
every("a", 1, 2);
every("a", "b");

declare function later<A extends unknown[]>(f: (...args: A) => void, ms: number, ...args: A): void;
later((text: string, count: number) => {
  text.repeat(count);
}, 1, "a", 2);
later((text: string) => {
  text.trim();
}, 1, 2);
declare function list<A extends unknown[]>(...args: A): A;
export const listed: [string, number] = list("a", 1);
export const badList: [number, number] = list("a", 1);

// A function where another is expected.
declare let plain: (name: string, count: number) => void;
declare let packed: (...args: [string, number]) => void;
declare let anyNumbers: (...args: number[]) => void;
plain = packed;
packed = plain;
plain = anyNumbers;
declare let needed: (flag: boolean) => void;
declare let left: (flag?: boolean) => void;
left = needed;
needed = left;
