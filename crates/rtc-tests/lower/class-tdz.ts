// @throws: Late
// A class read by a function that runs before its declaration throws.
function make(): number {
  return new Late().value;
}

const early = make();

class Late {
  value: number = early;
}

export function run(): string {
  return `${make()}`;
}
