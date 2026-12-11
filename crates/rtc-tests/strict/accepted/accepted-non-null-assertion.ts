// milestone: M1
function main(): void {
  const scores = new Map<string, number>([["ada", 10]]);
  const ada = scores.get("ada")!;
  console.log(ada + 1);
  const values = [3, 1, 2];
  const first = values[0]!;
  console.log(first * 2);
  try {
    const missing = scores.get("bob")!;
    console.log(missing.toFixed(1));
  } catch (e) {
    console.log(e instanceof TypeError ? "TypeError" : "other");
  }
}

main();
