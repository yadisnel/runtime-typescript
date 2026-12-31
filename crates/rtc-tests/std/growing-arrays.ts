// Lists that begin empty and without a type, and what they are given: promises, functions, lists and texts keep their
// type in the list that `push`, `unshift` and an index make grow.
async function later(value: string): Promise<string> {
  return value;
}

async function promises(): Promise<string> {
  const numbers = [];
  numbers.push(Promise.resolve(1));
  numbers.push(Promise.resolve(2), Promise.resolve(3));
  const sum = (await Promise.all(numbers)).reduce((all, one) => all + one, 0);
  const first = await numbers[0];
  const texts = [];
  for (const name of ["a", "b"]) {
    texts.push(later(name));
  }
  const nothing = [];
  nothing.unshift(Promise.resolve());
  await Promise.all(nothing);
  return `${sum} ${first} ${(await Promise.all(texts)).join("")} ${nothing.length}`;
}

async function mixed(): Promise<string> {
  const some = [];
  some.push(Promise.resolve(1));
  some.push(later("two"));
  const at = [];
  at[0] = later("index");
  let again = [];
  again.push(later("lost"));
  again = [];
  again.push(later("kept"));
  return `${(await Promise.all(some)).join("+")} ${await at[0]} ${(await Promise.all(again)).join("")}`;
}

function functions(): string {
  const calls = [];
  calls.push(() => 1);
  calls.push(() => 2);
  const lists = [];
  lists.push([1, 2]);
  lists.push([3]);
  const maps = [];
  maps.push(new Map<string, number>([["a", 1]]));
  const dates = [];
  dates.push(new Date(0));
  const total = calls.map((call) => call()).join("");
  return `${total} ${lists.map((list) => list.length).join("")} ${maps[0]?.get("a")} ${dates[0]?.getTime()}`;
}

export async function run(): Promise<string> {
  return [await promises(), await mixed(), functions()].join(" | ");
}
