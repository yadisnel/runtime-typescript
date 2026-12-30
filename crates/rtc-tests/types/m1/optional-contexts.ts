// A function without types gets `undefined` too for a parameter that its context lets out.
type Act = () => string;
const said: (act?: Act) => string = (act) => (act === undefined ? "none" : act());
const long: (text?: string) => number = (text) => text.length;
const given: (text?: string) => number = (text = "a") => text.length;
function later(): (act?: Act) => string {
  return (act) => act?.() ?? "none";
}
const all: string = said() + later()(() => "b") + long("c") + given();
export { all, long };
