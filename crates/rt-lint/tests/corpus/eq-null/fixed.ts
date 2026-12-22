export function a(name: string | undefined, age: number | null): boolean {
  if (name === undefined) { // finds lint::eq-null
    return false;
  }
  return null !== age; // finds lint::eq-null
}
