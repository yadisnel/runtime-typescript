export function a(list: number[]): number {
  const n = 1;
  if (list.length > 0) {
    const n = 2; // finds lint::shadowing
    return n;
  }
  for (const list of [[1], [2]]) { // finds lint::shadowing
    console.log(list);
  }
  return n;
}
