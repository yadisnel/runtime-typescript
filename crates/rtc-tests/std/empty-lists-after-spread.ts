// An empty list written in an object after `...other` takes the element type of its property.
interface Options {
  name: string;
  labels: readonly string[];
  sizes: number[];
}

const base = { name: "a" };

function given(options: Options): string {
  options.sizes.push(options.labels.length);
  return `${options.name} ${options.labels.join()} ${options.sizes.join()}`;
}

function again(options: Options): Options {
  return { ...options, sizes: [] };
}

export function run(): string {
  const written: Options = { ...base, labels: [], sizes: [] };
  const changed = again({ ...base, labels: ["x", "y"], sizes: [1] });
  return [given({ ...base, labels: [], sizes: [] }), given(written), given(changed)].join("; ");
}
