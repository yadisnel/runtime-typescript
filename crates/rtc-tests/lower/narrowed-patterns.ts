interface Options {
  size?: number;
  name: string | number;
  inner?: { label: string | null };
}

function read(options: Options, pair: [number | string, number]): string {
  let out = "";
  if (options.size !== undefined && typeof options.name === "string") {
    const { size, name } = options;
    out += `${size + 1} ${name.length} `;
  }
  if (options.inner?.label != null) {
    const { label } = options.inner;
    out += `${label.length} `;
  }
  if (typeof pair[0] === "number") {
    let first = 0;
    [first] = pair;
    out += `${first + 1}`;
  }
  return out;
}

export function run(): string {
  return `${read({ size: 1, name: "ab" }, [4, 1])}|${read({ name: 3, inner: { label: "xyz" } }, ["a", 1])}`;
}
