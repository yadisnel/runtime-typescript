// A tuple spread in a literal gives its elements one by one to a tuple, and all of them to an array.
export function run(): string {
  const pair: [number, number] = [1, 2];
  const log: string[] = [];
  const count = (): [number, string] => {
    log.push("made");
    return [log.length, "c"];
  };
  const triple: [string, number, number] = ["t", ...pair];
  const list = [...pair, 4];
  let out = `${triple[0]}${triple[1]}${triple[2]} ${list.length} ${list[2]}`;
  const wide: [number, string, boolean] = [...count(), true];
  out += ` ${wide[0]}${wide[1]}${wide[2]} ${log.length}`;
  for (const n of pair) out += ` ${n}`;
  for (const part of triple) out += ` ${typeof part === "string" ? part : part + 1}`;
  const [head, ...tail] = triple;
  out += `;${head}${tail.length}${tail[1]}`;
  const mixed: (string | number)[] = [...triple, ...list, ...count()];
  mixed.push(...pair);
  return `${out} ${mixed.length} ${mixed.join()}`;
}
