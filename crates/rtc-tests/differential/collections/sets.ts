// `Map` and `Set`: the order of the entries, the keys `NaN` and `-0`, changes in a walk and the operations of sets.

function shown<T>(values: Iterable<T>): string {
  return [...values].map(String).join();
}

export function run(): string {
  const lines: string[] = [];
  const map = new Map<number | string, string>([[NaN, "not"], [-0, "zero"], ["0", "text"], [1, "one"]]);
  map.set(NaN, "again").set(1, "uno");
  lines.push(`${shown(map.keys())} ${shown(map.values())} ${map.size} ${map.get(0)} ${map.has(NaN)} ${Object.is([...map.keys()][1], 0)}`);
  map.delete(1);
  map.set(1, "last");
  lines.push(shown(map.keys()), `${map.delete("none")} ${map.get("none")}`);

  const seen: number[] = [];
  const walked = new Set([1, 2, 3]);
  for (const value of walked) {
    seen.push(value);
    if (value < 6) {
      walked.add(value + 3);
    }
    walked.delete(2);
  }
  lines.push(`${seen.join()} ${shown(walked)}`);
  const left: string[] = [];
  const cleared = new Map([["a", 1], ["b", 2]]);
  cleared.forEach((value, key) => {
    left.push(`${key}${value}`);
    cleared.clear();
    if (left.length < 3) {
      cleared.set("c", 3);
    }
  });
  lines.push(`${left.join()} ${cleared.size}`);

  const [a, b] = [new Set([1, 2, 3, 4]), new Set([4, 2, 9])];
  lines.push([a.union(b), a.intersection(b), b.intersection(a), a.difference(b), a.symmetricDifference(b)].map(shown).join(" "));
  lines.push(`${new Set([2]).isSubsetOf(a)} ${a.isSupersetOf(b)} ${a.isDisjointFrom(new Set([7]))} ${new Set("hello").size}`);
  const groups = Map.groupBy([1, 2, 3, 4, 5], (value) => value % 2 === 0 ? "even" : "odd");
  lines.push([...groups].map(([key, values]) => `${key}=${values.join("+")}`).join());
  const keys = [{ id: 1 }, { id: 1 }];
  lines.push(`${new Set([...keys, ...keys]).size} ${new Map(keys.map((key) => [key, key.id])).size}`);
  return lines.join("\n");
}

console.log(run());
