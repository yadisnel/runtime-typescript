// The methods that a `RegExp` has under the symbols that the members of `String` look for.
export function run(): string {
  const every = /[a-c]/g;
  const matches = every[Symbol.match]("abcd");
  const all = [...every[Symbol.matchAll]("cab")].map((match) => `${match[0]}${match.index}`);
  const parts = [
    matches === null ? "none" : matches.join(""),
    all.join(""),
    every[Symbol.replace]("a-d", "<$&>"),
    every[Symbol.replace]("b-d", (match) => match.toUpperCase()),
    String(/d/[Symbol.search]("abcd")),
    /-/[Symbol.split]("a-b-c").join(""),
    /-/[Symbol.split]("a-b-c", 2).join(""),
    String(/z/[Symbol.match]("abc")),
  ];
  return parts.join(" ");
}
