// milestone: M1
function total(text: string): number {
  const data: unknown = JSON.parse(text);
  if (typeof data !== "object" || data === null || !("items" in data)) {
    return -1;
  }
  const items = data.items;
  if (!Array.isArray(items)) {
    return -2;
  }
  let sum = 0;
  for (const item of items) {
    if (typeof item === "object" && item !== null && "price" in item && typeof item.price === "number") {
      sum += item.price;
    }
  }
  return sum;
}

function main(): void {
  console.log(total('{"items":[{"price":2},{"price":3.5},{"name":"free"}]}'));
  console.log(total('{"items":"none"}'));
  console.log(total("[1,2]"));
}

main();
