// A member with its name in brackets is the one with it after a dot.
class Counter {
  private count = 0;
  static made = 1;
  add(by: number): this {
    this["count"] += by;
    return this;
  }
  get ["total"](): number {
    return this["count"];
  }
}

const values = { size: 4, "other-size": 6 };

export function run(): string {
  const list = [3, 1, 2];
  const maybe: number[] | undefined = list.length > 2 ? list : undefined;
  const text = "abc";
  const known = new Map([["a", 1]]);
  const counter = new Counter();
  const sorted = list["slice"](1)["sort"]();
  const parts = [maybe?.["slice"](2), maybe?.["length"], text["toUpperCase"](), text["length"], known["get"]("a")];
  counter["add"](2)["add"](3);
  Counter["made"] += 1;
  values["size"] = 5;
  values["size"]++;
  values["other-size"] = 7;
  const literal = { of: 1, "not a name": 2 };
  literal["of"] = 8;
  literal["not a name"] += 1;
  const last = [counter["total"], counter["count"], Counter["made"], values["size"], values["other-size"]];
  return [sorted, parts, last, [literal["of"], literal["not a name"]]].map((group) => group.join()).join(" ");
}
