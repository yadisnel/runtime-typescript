// The literal `[]` in a place without a type, whose elements are of type `never`, where an array of another type is asked
// for (009 FR-001, JD-035).

interface Styles {
  readonly css: readonly string[];
  readonly head: string;
}

function shown({ css, head }: Styles): string {
  return css.length === 0 ? head : css.map((rules) => `<${rules}>`).join("");
}

/** The two branches have a type each, and the property is one of the two. */
function chosen(waits: boolean): string {
  const styles = waits ? { css: [], head: "head" } : { css: ["a", "b"], head: "" };
  return `${styles.css.length} ${shown(styles)}`;
}

function read(list: readonly string[]): string {
  let all = `${list.length}`;
  for (const one of list) {
    all += one;
  }
  return `${all}${list.map((one) => one.length).length}${list.at(0) ?? "-"}${list.includes("a")}`;
}

function add(list: string[]): void {
  list.push("a");
}

function pushed(): string {
  const own = { list: [] };
  try {
    add(own.list);
    return `pushed ${own.list.length}`;
  } catch (error) {
    return error instanceof TypeError ? `${error.code} ${own.list.length}` : "?";
  }
}

export function run(): Promise<string> {
  const own = { list: [], deep: { list: [] } };
  const wide: readonly (string | number)[] = own.list;
  const nested: { deep: { list: readonly number[] } } = own;
  const either: readonly string[] | readonly number[] = own.deep.list;
  return Promise.resolve([
    chosen(true),
    chosen(false),
    read(own.list),
    `${wide.length} ${nested.deep.list.length} ${either.length} ${JSON.stringify(own)}`,
    `${[...own.list, ...["b"]].length} ${wide === own.list}`,
    pushed(),
  ].join("\n"));
}
