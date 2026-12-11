// milestone: M0
function parse(text: string): unknown {
  return JSON.parse(text);
}

const value = parse("1");
console.log(typeof value === "number" ? value + 1 : 0);
