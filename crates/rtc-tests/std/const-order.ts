// The fields of the argument of a `const` type parameter keep the order that they are written in.
function named<const T extends object>(value: T): T {
  return value;
}

export function run(): string {
  const made = named({ service: "api", files: [1, 2], area: { zone: "b", all: true } });
  const other = { made, first: true };
  return `${JSON.stringify(made)} ${Object.keys(made).join()} ${JSON.stringify(other)}`;
}
