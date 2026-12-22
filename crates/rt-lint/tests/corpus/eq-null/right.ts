export function a(name: string | null | undefined, age: number | null): boolean {
  return name == null || age === null;
}
export const b = (value: unknown): boolean => value == null;
