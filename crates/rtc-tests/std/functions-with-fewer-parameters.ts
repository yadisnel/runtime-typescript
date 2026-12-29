// A function that takes the place of an absent one may have fewer parameters than it, so both are seen as one that
// takes what any of them does.
type Change = (items: string[], place: number) => void;

function nothing(): void {}

function byDefault(change: Change = () => {}): string {
  const items = ["a"];
  change(items, 1);
  return items.join();
}

function byName(change: Change = nothing): string {
  const items = ["b"];
  change(items, 2);
  return items.join();
}

function orElse(given?: Change): string {
  const change = given ?? (() => {});
  const items = ["c"];
  change(items, 3);
  return items.join();
}

function assigned(given?: Change): string {
  let change = given;
  change ??= () => {};
  const items = ["d"];
  change(items, 4);
  return items.join();
}

function counted({ count = () => 0 }: { count?: (items: string[]) => number } = {}): number {
  return count(["e", "f"]);
}

async function later(change: Change = () => {}): Promise<string> {
  const items = ["g"];
  await null;
  change(items, 5);
  return items.join();
}

export async function run(): Promise<string> {
  const change: Change = (items, place) => {
    items.push(String(place));
  };
  const lines = [
    `${byDefault()} ${byDefault(change)}`,
    `${byName()} ${byName(change)}`,
    `${orElse()} ${orElse(change)}`,
    `${assigned()} ${assigned(change)}`,
    `${counted()} ${counted({ count: (items) => items.length })}`,
    `${await later()} ${await later(change)}`,
  ];
  return lines.join("\n");
}
