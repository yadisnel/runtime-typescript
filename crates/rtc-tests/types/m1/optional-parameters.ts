function needs(value: number): number {
  return value;
}

const contextual: (a: string, b: number) => void = function (a, b?) {
  needs(b);
};

function annotated(a: string, b?: number): number {
  if (b === undefined) {
    return 0;
  }
  return needs(b) + needs(a.length);
}

function direct(b?: number): number {
  return needs(b);
}

export { contextual, annotated, direct };
