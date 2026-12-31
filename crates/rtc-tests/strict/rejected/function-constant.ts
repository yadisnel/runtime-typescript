// milestone: M0
function wants(handler: (a: number, b: number) => number): number {
  return handler.length;
}
console.log(wants((a, b) => a + b));
