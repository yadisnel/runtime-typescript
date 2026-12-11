// milestone: M1
function merge(a: { x: number }, b: { y: number }): { x: number; y: number } {
  return { ...a, ...b };
}

console.log(merge({ x: 1 }, { y: 2 }).y);
