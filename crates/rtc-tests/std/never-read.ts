/** A variable that TypeScript says has no value, read where the program gets with one: an error, in rt a `TypeError`. */
function shown<T>(items: Iterable<T>): string {
  if (typeof items === "string") {
    return "a text";
  }
  return "a list";
}

function kept<T>(items: Iterable<T>): string {
  if (typeof items === "string") {
    const none: never = items;
    return none;
  }
  return "a list";
}

export function run(): string {
  const out = [shown("ab"), shown(["a"]), kept(["a"])];
  try {
    out.push(kept("ab"));
  } catch (error) {
    out.push(error instanceof TypeError ? "TypeError" : "?");
  }
  return out.join();
}
