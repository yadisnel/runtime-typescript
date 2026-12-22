// What is left of `unknown` once it is not `null` or `undefined` may be a primitive, which `in` does not take (TS2638).
export function truthy(value: unknown): boolean {
  if (value) {
    return "name" in value;
  }
  return false;
}

export function guarded(value: unknown): boolean {
  if (value && typeof value === "object") {
    return "name" in value;
  }
  return value != null && value instanceof Object && "name" in value;
}

export function plain(value: object, optional: { name?: string }): boolean {
  return "name" in value || "name" in optional;
}
