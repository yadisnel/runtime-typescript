// milestone: M0
interface Row {
  title: string;
  cells: string[];
}
function show(row: Row): string {
  return `${row.title}: ${row.cells.join()}`;
}

console.log(show({ title: "a", cells: ["b", "c"] }));
