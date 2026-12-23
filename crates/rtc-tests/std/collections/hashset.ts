import { HashSet } from "rt:collections";

function shown(set: HashSet<string>): string {
  return `${set.size}:${[...set.values()].sort().join("")}`;
}

function of(letters: string): HashSet<string> {
  return new HashSet(letters.split(""));
}

export function run(): string {
  const set = of("abca");
  const lines = [shown(set), `${set.add("a")} ${set.add("d")} ${set.has("d")} ${set.delete("d")} ${set.delete("d")}`];
  const other = of("bcz");
  lines.push(`${shown(set.union(other))} ${shown(set.intersection(other))} ${shown(set.difference(other))}`);
  lines.push(`${of("ab").isSubsetOf(set)} ${other.isSubsetOf(set)} ${of("").isSubsetOf(set)} ${set.isSubsetOf(set)}`);
  lines.push(`${shown(set)} ${shown(other)}`);
  let walked = "";
  for (const letter of set) {
    walked += letter;
    set.delete(letter);
  }
  lines.push(`${walked.length} ${shown(set)}`);
  const many = of("abcdefghijklmnopqrstuvwxyz");
  many.retain((letter) => "aeiou".includes(letter));
  lines.push(shown(many));
  many.clear();
  lines.push(`${shown(many)} ${many.add("a")} ${shown(many)}`);
  const words = new HashSet<string>();
  for (let i = 0; i < 20000; i += 1) {
    words.add(`word ${i % 10000}`);
  }
  lines.push(`${words.size} ${words.has("word 9999")} ${words.has("word 10000")}`);
  return lines.join("\n");
}
