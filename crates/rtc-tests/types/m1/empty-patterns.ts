// A pattern without names still needs a value that is neither null nor undefined.
declare const c: boolean;
declare function maybe(): { a: number } | undefined;
const {} = null; const {} = undefined; const {} = c ? {} : null; const {} = c ? null : undefined; const {} = maybe();
({} = null); ({} = maybe());
function f({}: { a: number } | undefined) { return 0; }
const { a: {} } = { a: maybe() };
const {} = { a: 1 }; const {} = "text"; const {}: { a?: number } = {};
(({}) => 0)(undefined);
export { f };
