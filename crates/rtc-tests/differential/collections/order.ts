// The order of the entries of a `Map` and a `Set`, the keys that are the same and the changes while one is walked.

function maps(): string[] {
  const map = new Map<number | string, string>([[1, "a"], ["1", "b"], [NaN, "c"], [0, "d"]]);
  map.set(NaN, "e").set(-0, "f").set(2, "g");
  const lines = [[...map].map(([key, value]) => `${typeof key} ${key}=${value}`).join()];
  map.delete(1);
  map.set(1, "again");
  lines.push([...map.keys()].join(), [...map.values()].join(), `${map.size} ${map.has(NaN)} ${map.get("none")}`);
  const seen: string[] = [];
  for (const [key] of map) {
    seen.push(String(key));
    if (key === 0) {
      map.delete("1");
      map.delete(2);
      map.set("new", "n");
    }
  }
  lines.push(seen.join());
  map.forEach((value, key) => {
    seen.push(`${key}${value}`);
    map.delete(key);
  });
  lines.push(seen.join(), String(map.size));
  return lines;
}

function sets(): string[] {
  const one = new Set([3, 1, 2, 3, 1]);
  const other = new Set([2, 5, 3]);
  const lines = [one.union(other), one.intersection(other), one.difference(other), one.symmetricDifference(other)];
  const told = [one.isSubsetOf(other), one.isSupersetOf(new Set([1])), one.isDisjointFrom(new Set([9]))];
  const walked: number[] = [];
  for (const value of one) {
    walked.push(value);
    if (value < 8) {
      one.add(value * 2);
    }
    if (value === 1) {
      one.delete(3);
      one.add(3);
    }
  }
  return [...lines.map((set) => [...set].join()), told.join(), walked.join(), [...one].join()];
}

function many(): string {
  const counts = new Map<string, number>();
  for (let i = 0; i < 2000; i += 1) {
    const key = `k${(i * 7919) % 271}`;
    counts.set(key, (counts.get(key) ?? 0) + 1);
    if (i % 3 === 0) {
      counts.delete(`k${i % 271}`);
    }
  }
  return `${counts.size} ${[...counts].slice(0, 12).map((entry) => entry.join(":")).join()}`;
}

function byObject(): string {
  const [one, other] = [{ id: 1 }, { id: 1 }];
  const map = new Map([[one, "one"], [other, "other"]]);
  const weak = new WeakMap([[one, 1]]);
  return `${map.size} ${map.get(one)} ${map.get({ id: 1 })} ${weak.has(one)} ${weak.has(other)}`;
}

export function run(): string {
  const groups = Map.groupBy([1, 2, 3, 4, 5], (value) => value % 2 === 0);
  const grouped = [...groups].map(([key, values]) => `${key}:${values.join("+")}`).join();
  return [...maps(), ...sets(), many(), byObject(), grouped].join("\n");
}

console.log(run());
