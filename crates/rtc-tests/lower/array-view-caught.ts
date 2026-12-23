// Node keeps every value: an array of numbers with a string in it is what JD-043 leaves out.
type Value = string | number;

function tried(items: Value[], value: Value): string {
  try {
    items[0] = value;
    items.push(value);
  } catch {
    return `caught ${items.length}`;
  }
  return `kept ${items.length}`;
}

export function run(): string {
  const words = ["c"];
  const numbers = [1];
  return `${tried(words, "d")} ${tried(words, 1)} ${tried(numbers, 1)} ${words[0]}${words[1]}`;
}
