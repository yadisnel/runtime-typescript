// divergence: JD-027
// `Object.freeze` gives a read-only type and changes no object.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  const point = { x: 1 };
  Object.freeze(point);
  return `${told(() => {
    point.x = 2;
  })} ${point.x}`;
}

console.log(run());
