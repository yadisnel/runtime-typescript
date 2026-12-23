// milestone: M0
function added(lists: number[][], list: number[]): number[][] {
  return [...lists, list];
}

console.log(added([[1]], [2]).length);
