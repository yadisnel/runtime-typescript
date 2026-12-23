// Code that runs in the initialization of the module and inside a request allocates in each one's region.
function parse(text: string): { parts: string[] } {
  return { parts: text.split(",") };
}
const settings = parse("a,b").parts.length;
function outside(): number {
  const parts = ["x"];
  return parts.length;
}
const extra = outside();
// The server calls it for each request.
export function fetch(): number {
  return parse("c,d").parts.length + settings + extra;
}
