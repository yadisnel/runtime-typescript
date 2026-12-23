// milestone: M0
interface Row extends Array<string> {
  title: string;
}
function show(row: Row): string {
  return `${row.title}: ${row.join()}`;
}

console.log(show);
