// milestone: M0
function main(): void {
  const grid = [
    [1, 2, 3],
    [4, 5, 6],
    [7, 8, 9],
  ];
  let found = "";
  outer: for (let r = 0; r < grid.length; r++) {
    const row = grid[r] ?? [];
    for (let c = 0; c < row.length; c++) {
      if (row[c] === 5) {
        found = `${r},${c}`;
        break outer;
      }
    }
  }
  console.log(found);
  let skipped = 0;
  rows: for (const row of grid) {
    for (const value of row) {
      if (value % 2 === 0) {
        skipped++;
        continue rows;
      }
    }
  }
  console.log(skipped);
}

main();
