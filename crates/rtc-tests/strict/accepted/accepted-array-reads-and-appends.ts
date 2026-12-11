// milestone: M0
function main(): void {
  const values = [10, 20, 30];
  console.log(values[2], values[3], values[-1]);
  const fourth = values[3] ?? 0;
  console.log(fourth);
  values[values.length] = 40;
  values.push(50);
  console.log(values.length, values.join(","));
  values.length = 2;
  console.log(values.length, values.join(","));
}

main();
