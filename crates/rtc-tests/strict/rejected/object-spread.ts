// milestone: M1
function merge<T, U>(a: T, b: U) {
  return { ...a, ...b };
}

console.log(merge({ x: 1 }, { y: 2 }));
