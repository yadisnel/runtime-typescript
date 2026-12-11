// milestone: M0
function call(f: () => unknown): unknown {
  return f();
}

console.log(call(() => 1));
