// milestone: M1
function delay(value: number): Promise<number> {
  return new Promise((resolve) => setTimeout(() => resolve(value), 1));
}

async function sum(values: number[]): Promise<number> {
  let total = 0;
  for (const v of values) {
    total += await delay(v);
  }
  return total;
}

async function main(): Promise<void> {
  console.log(await sum([1, 2, 3]));
  const all = await Promise.all([delay(4), delay(5)]);
  console.log(all.join(","));
  try {
    await Promise.reject(new Error("rejected"));
  } catch (e) {
    console.log(e instanceof Error ? e.message : "other");
  }
}

void main();
