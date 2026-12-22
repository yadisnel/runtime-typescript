// milestone: M1
// The text of each type, and the narrowing of a value that was read.
interface User {
  id: number;
  name: string;
  tags: readonly string[];
  born: Date;
  parent?: User | undefined;
  score: number | null;
}
const user: User = { id: 1, name: "a\"\u2028\ud800", tags: ["x", "y"], born: new Date(0), score: NaN };
console.log(JSON.stringify(user));
console.log(JSON.stringify({ ...user, parent: user }, ["parent", "id", "tags"], 2));
console.log(JSON.stringify([undefined, -0, 1e21, "é"]), JSON.stringify(undefined) === undefined);
const read: unknown = JSON.parse('{"list":[1,2.5,"three",null,true],"b":1,"a":2,"1":0}');
if (typeof read === "object" && read !== null && "list" in read && Array.isArray(read.list)) {
  console.log(read.list.length, JSON.stringify(read));
}
for (const text of ["", "{", "[1,]", "01", "\"\t\"", "nul"]) {
  try {
    JSON.parse(text);
    console.log("accepted");
  } catch (e) {
    console.log(e instanceof SyntaxError);
  }
}
