const pairs: [string, number][] = [["a", 1]];
let total = 0;
for (const [name, count] of pairs) {
  total += count;
  const label: number = name;
}
for (let [same, same] of [[1, 2]]) {
  total += same;
}
let items = [1];
for (let items of items) {
  total += items;
}

const fixed = `abc${0}def`;
const exact: "abc0def" = fixed;
const wrong: "abc" = fixed;
let loose = `abc${0}def`;
const widened: "abc0def" = loose;
function describe(count: number): string {
  switch (`size${1}`) {
    case `size`:
      return "a";
    case `size1`:
      return "b";
  }
  return `count ${count}`;
}

if (2) {
  total += 1;
} else if (1) {
  total += 2;
} else if (0) {
  total += 3;
}

export { total, exact, wrong, widened, describe };
