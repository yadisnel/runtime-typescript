// milestone: M0
function max(...values: number[]): number {
  return Math.max(...values);
}

function main(): void {
  const left = [1, 2, 3];
  const right = [4, 5];
  const all = [0, ...left, ...right, 6];
  console.log(all.join(" "), all.length);
  console.log(max(...all));
  const copy = [...left];
  copy.push(99);
  console.log(left.length, copy.length);
  const letters = [..."abc"];
  console.log(letters.join("|"));
}

main();
