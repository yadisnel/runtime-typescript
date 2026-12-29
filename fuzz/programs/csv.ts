// The program of `fuzz/targets/csv.rs`: tells the rows of a CSV text, which it writes and reads again.
import { csv, type CsvOptions } from "rt:encoding";

interface Pair {
  first: string;
  second: string;
}

function told(rows: readonly Pair[]): string {
  return rows.map(({ first, second }) => `${first.length}:${first}${second.length}:${second}`).join("\n");
}

export function run(form: string, text: string): string {
  const options: CsvOptions<Pair> = {
    delimiter: form.charAt(0),
    quote: form.charAt(1),
    trim: form.charAt(2) === "t",
    header: false,
  };
  let rows: Pair[] = [];
  try {
    rows = csv.parse<Pair>(text, options);
  } catch (error) {
    return error instanceof SyntaxError ? `${error.code}` : "another error";
  }
  const out = told(rows);
  const again = told(csv.parse<Pair>(csv.stringify<Pair>(rows, options), options));
  return again === out ? out : `written as others: ${again}`;
}
