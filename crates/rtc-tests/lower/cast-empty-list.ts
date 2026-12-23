// A list written where nothing gives its type, as the list that a cast names.
export function run(): string {
  const numbers = [] as number[];
  numbers.push(1, 2);
  const people = [] as { name: string }[];
  people.push({ name: "Ada" });
  const pair = [3, "three"] as [number, string];
  const read = [4, 5] as readonly number[];
  return `${numbers.length} ${people[0]?.name} ${pair[1]} ${read.length}`;
}
