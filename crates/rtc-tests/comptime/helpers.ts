// A closure that the build runs uses functions that constants of the module hold. Giving a constant its value does not
// call the functions that are written in it.

const calls: string[] = [];
const note = (name: string): string => {
  calls.push(name);
  return name.toUpperCase();
};
const greetings = {
  hello: (name: string): string => `Hello, ${note(name)}`,
  all: (names: readonly string[]): string[] => names.map((name) => greetings.hello(name)),
};
const greeted = comptime(() => ({ texts: greetings.all(["Ada", "Alan"]), calls: calls.length }));

export function run(): string {
  return `${greeted.texts.join(", ")} ${greeted.calls}`;
}
