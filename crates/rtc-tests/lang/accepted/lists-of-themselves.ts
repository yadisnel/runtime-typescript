// milestone: M1
// A list whose type names itself goes where one of another such type is asked for, also as what a function gives or takes.

type Words = string | readonly Words[];
type Values = string | number | undefined | readonly Values[];
type Later = Values | Promise<Values>;

function sizeOf(value: Values): number {
  if (value === undefined) {
    return 0;
  }
  if (typeof value === "string") {
    return value.length;
  }
  return typeof value === "number" ? value : value.reduce<number>((all, one) => all + sizeOf(one), 0);
}

const nested: Words = ["ab", ["c", ["def"]]];
const given = (props: { children: Words }): Words => props.children;
const shown: (props: { children: Words }) => Values = given;
const later: (props: { children: Words }) => Later = (props) => props.children;

console.log(sizeOf(nested), sizeOf(shown({ children: nested })), sizeOf(shown({ children: "abcd" })));
const answer = later({ children: [nested, "x"] });
console.log(answer instanceof Promise ? "a promise" : sizeOf(answer));
