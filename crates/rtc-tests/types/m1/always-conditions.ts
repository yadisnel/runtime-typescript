enum Level {
  None = 0,
  Some = 1,
  Text = "",
}

const pick = Level.None ? "a" : "b";
let total = 0;
if (Level.Some) {
  total += 1;
}
if (Level.Text) {
  total += 2;
}

const box = { size: 1 };
const list = [1];
const sameBox = box === { size: 1 };
const otherList = [1] !== list;
const nothing = (): void => {};
const sameFunction = nothing === function (): void {};

if (total > 1);
total += 3;

export { pick, total, sameBox, otherList, sameFunction };
