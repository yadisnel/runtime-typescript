interface Forgotten { // finds lint::unused-variable
  id: number;
}
type Used = { id: number; name: string };
const top = 1; // finds lint::unused-variable
function helper(): number { // finds lint::unused-variable
  return 2;
}
export function sum(a: number, b: number): number { // finds lint::unused-variable
  let score = 0; // finds lint::unused-variable
  score += a;
  score++;
  return a;
}
export function name({ id, name }: Used): string { // finds lint::unused-variable
  return name;
}
export function attempt(run: () => void): boolean {
  try {
    run();
    return true;
  } catch (error) { // finds lint::unused-variable
    return false;
  }
}
export function hidden(list: [string, number][]): number {
  let last = 0;
  for (const [key, item] of list) { // finds lint::unused-variable
    last = item;
  }
  return last;
}
