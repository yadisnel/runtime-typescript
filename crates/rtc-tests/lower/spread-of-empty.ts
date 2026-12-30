// The spread of `{}` or an object: the type of the empty one takes any value, a function included.

interface Options {
  id: number;
  name?: string;
  size?: number;
}

function options(name: string | null, size?: number): Options {
  return { id: 1, ...(name === null ? {} : { name }), ...(size === undefined ? {} : { size }) };
}

function shown(options: Options): string {
  return `${options.id} ${options.name ?? "-"} ${options.size ?? "-"}`;
}

export function run(): string {
  return [options(null), options("a"), options(null, 2), options("b", 3)].map(shown).join("\n");
}
