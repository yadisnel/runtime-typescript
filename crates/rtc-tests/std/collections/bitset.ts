import { BitSet } from "rt:collections";

function thrown(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? `${error.code} ${error.message}` : "another error";
  }
}

function shown(set: BitSet): string {
  let out = "";
  for (const at of set) {
    out += `${at},`;
  }
  return `${set.count()}/${set.size}: ${out}`;
}

export function run(): string {
  const lines: string[] = [];
  const set = new BitSet(10);
  lines.push(shown(set));
  for (const at of [0, 3, 31, 32, 62, 63, 64, 200] satisfies i64[]) {
    set.set(at);
  }
  lines.push(shown(set));
  lines.push(`${set.get(3)} ${set.get(4)} ${set.get(63)} ${set.get(200)} ${set.get(201)} ${set.get(-1)}`);
  set.set(3, false);
  set.flip(4);
  set.flip(63);
  set.flip(300);
  set.clear(0);
  set.clear(1000);
  lines.push(shown(set));
  const other = new BitSet();
  other.set(4);
  other.set(5);
  lines.push(shown(set.and(other)));
  lines.push(shown(set.or(other)));
  lines.push(shown(other.xor(set)));
  set.clear();
  lines.push(shown(set));
  lines.push(thrown(() => set.set(-1)));
  lines.push(thrown(() => set.flip(-2)));
  lines.push(thrown(() => new BitSet(-1).clear()));
  return lines.join("\n");
}
