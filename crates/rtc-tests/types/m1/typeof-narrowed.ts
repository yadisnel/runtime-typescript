function narrowed(value: number | string): (arg: typeof value) => boolean {
  if (typeof value === "number") {
    const check = (arg: typeof value): boolean => arg > 0;
    return check;
  }
  return () => true;
}

function literal(value: number | string): { (arg: typeof value): boolean } {
  if (typeof value === "number") {
    const check: { (arg: typeof value): boolean } = () => true;
    return check;
  }
  return () => true;
}

function local(value: number | string): number {
  if (typeof value === "number") {
    const copy: typeof value = "text";
    return copy;
  }
  return 0;
}

export { narrowed, literal, local };
