// CSV with typed rows: the rules of RFC 4180, section 2, and the options.

import { csv } from "rt:encoding";
import { ValidationError } from "rt:validate";

interface Item {
  id: i64;
  name: string;
  price?: number;
  active?: boolean;
}

interface Pair {
  a: string;
  b: string;
}

function show(rows: readonly Pair[]): void {
  console.log(JSON.stringify(rows));
}

function refused(run: () => unknown): void {
  try {
    run();
    console.log("accepted");
  } catch (error) {
    if (error instanceof ValidationError) {
      console.log(error.issues.map((issue) => `${issue.path} ${issue.code}`).join(", "));
    } else {
      console.log(error instanceof SyntaxError ? `${error.code}: ${error.message}` : "another error");
    }
  }
}

const items = csv.parse<Item>("id,name,price,active\r\n1,Ana,2.5,true\r\n9007199254740993,\"B, \"\"C\"\"\",,\r\n");
for (const { id, name, price, active } of items) {
  console.log(`${id} ${name} ${price} ${active}`);
}
refused(() => csv.parse<Item>("id,name\n1,a\nx,b\n3,c\ny,d\n"));

// The ends of line, one inside quotes, a last row without its own and a mark of the order of bytes.
show(csv.parse<Pair>("a,b\n1,2\r3,4\r\n\r\n5,\"6\r\n7\""));
show(csv.parse<Pair>("\ufeffb,a\n1,2"));
show(csv.parse<Pair>("a,b\n,\n\"\",\"\"\n"));
show(csv.parse<Pair>(""));
show(csv.parse<Pair>("a,b"));

// The options.
show(csv.parse<Pair>("1;'2;''3'", { delimiter: ";", quote: "'", columns: ["b", "a"] }));
show(csv.parse<Pair>("x,y\n1,2", { header: true, columns: ["a", "b"] }));
show(csv.parse<Pair>("1,2", { header: false }));
show(csv.parse<Pair>("a , b\n 1 , \" 2 \" \n", { trim: true }));
show(csv.parse<Pair>("a,b\n 1 , 2 \n"));

// What is no CSV.
refused(() => csv.parse<Pair>("a,b\n1,\"2"));
refused(() => csv.parse<Pair>("a,b\n1,\"2\"x"));
refused(() => csv.parse<Pair>("a,b\n1,2\"3"));
refused(() => csv.parse<Pair>("a,b\n1,2\n1"));
refused(() => csv.parse<Pair>("a,b\n", { delimiter: ",," }));
refused(() => csv.parse<Pair>("a,b\n", { delimiter: "\"" }));

// And back.
const written = csv.stringify<Item>([
  { id: 1, name: "Ana", price: 2.5, active: true },
  { id: 2, name: "B, \"C\"\n" },
  { id: 3, name: "" },
]);
console.log(JSON.stringify(written));
console.log(csv.stringify<Item>(csv.parse<Item>(written)) === written);
console.log(JSON.stringify(csv.stringify<Pair>([{ a: "1;", b: "2" }], { delimiter: ";", header: false, columns: ["b", "a"] })));
// A first field with the sign of the mark of the order of bytes keeps it.
const marked = csv.stringify<Pair>([{ a: "\ufeff1", b: "2" }], { header: false });
console.log(JSON.stringify(marked));
console.log(csv.parse<Pair>(marked, { header: false })[0]?.a.length);

export function run(): string {
  return "";
}
