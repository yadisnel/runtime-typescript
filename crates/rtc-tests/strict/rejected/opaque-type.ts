// milestone: M0
function call(f: Function): unknown {
  return f();
}

console.log(call(() => 1));
