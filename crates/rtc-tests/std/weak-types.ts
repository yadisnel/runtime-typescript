// A primitive behind an interface that it fits, or a function behind `object`, given where an interface of optional
// properties is asked for (JD-074): it throws there, and an object goes on.

interface Size {
  width?: number;
}

interface Shown extends Size {
  toString(): string;
}

function copied(size: Size): Size {
  return { ...size };
}

function tried(make: () => Size): string {
  try {
    return `${make().width}`;
  } catch (error) {
    return error instanceof TypeError ? error.message : "another error";
  }
}

export function run(): string {
  const out: string[] = [];
  const shown: Shown[] = [{ width: 1 }, "text", 5, true, Symbol.iterator, 6n];
  for (const given of shown) {
    out.push(tried(() => copied(given)));
    out.push(tried(() => given));
    out.push(tried(() => ({ ...given })));
  }
  const held: { size: Size }[] = [];
  for (const given of shown) {
    out.push(tried(() => {
      held.push({ size: given });
      return given;
    }));
  }
  out.push(`${held.length}`);
  const work: object = (): number => 1;
  out.push(tried(() => copied(work)));
  return out.join("\n");
}
