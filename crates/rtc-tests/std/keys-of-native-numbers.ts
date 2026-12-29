// @environment
// Maps and sets whose keys are integers of 64 bits, which a value of an unknown type has no place for.
const LARGE: i64 = 9_007_199_254_740_993;

function names(): Map<i64, string> {
  const all = new Map<i64, string>();
  all.set(LARGE, "large");
  all.set(LARGE - 1, "one less");
  all.set(-1, "negative");
  return all;
}

function unsigned(): string {
  const last: u64 = 18_446_744_073_709_551_615;
  const all = new Set<u64>([last, 0]);
  return `${all.has(last)} ${all.has(last - 1)} ${all.delete(last)} ${all.has(last)} ${all.size}`;
}

function found<K>(all: Map<K, string>, key: K): string {
  return all.get(key) ?? "nothing";
}

export function run(): string {
  const all = names();
  const asked: i64[] = [LARGE, LARGE - 1, LARGE + 1, -1];
  const lines = asked.map((key) => `${key}: ${all.get(key) ?? "nothing"}`);
  lines.push(
    `${all.has(LARGE)} ${all.has(LARGE + 1)}`,
    found(all, LARGE),
    found(new Map([["a", "b"]]), "a"),
  );
  lines.push(`${all.delete(LARGE)} ${all.delete(LARGE)} ${all.size}`, unsigned());
  return lines.join("\n");
}
