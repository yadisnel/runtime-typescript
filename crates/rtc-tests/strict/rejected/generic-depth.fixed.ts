// milestone: M1
function wrap(value: unknown[], depth: number): unknown[] {
  return depth === 0 ? value : wrap([value], depth - 1);
}

console.log(JSON.stringify(wrap([1], 3)));
