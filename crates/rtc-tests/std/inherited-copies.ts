// A copy of an object that only inherits a member of `Object` inherits it too.
interface Shown {
  size: number;
  toString(): string;
}

class Plain {
  size = 3;
}

function copies(shown: Shown): string {
  const copy: Shown = { ...shown };
  const { size, ...rest } = shown;
  return `${copy.toString()} ${rest.toString()} ${size} ${Object.keys(copy).join()} ${Object.keys(rest).join()}`;
}

export function run(): string {
  const plain: Shown = { size: 1 };
  const written: Shown = { size: 2, toString: () => "written" };
  return [copies(plain), copies(written), copies(new Plain())].join("\n");
}
