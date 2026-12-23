// The functions of `Promise` over values that are not arrays.
async function sum(values: Iterable<Promise<number>>): Promise<number> {
  let total = 0;
  for (const value of values) {
    total += await value;
  }
  return total;
}

export async function run(): Promise<string> {
  const out: string[] = [];
  const all = await Promise.all(new Set([Promise.resolve(1), Promise.resolve(2)]));
  out.push(all.join(" "));
  const named = new Map([["a", Promise.resolve("x")], ["b", Promise.resolve("y")]]);
  out.push((await Promise.all(named.values())).join(" "));
  out.push(await Promise.any(named.values()));
  out.push(await Promise.race(new Set(["first", "second"])));
  const settled = await Promise.allSettled(new Set([1, Promise.reject<number>(new Error("no"))]));
  out.push(settled.map((one) => one.status === "fulfilled" ? `${one.value}` : `${one.reason instanceof Error}`).join(" "));
  out.push((await Promise.all("ab")).join("-"));
  const words = await Promise.all(new Set([Promise.resolve("p"), Promise.resolve("q")]));
  out.push(`${await sum(new Set([Promise.resolve(3), Promise.resolve(4)]))} ${words.join(" ")}`);
  return out.join("\n");
}
