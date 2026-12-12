function* computedNames() {
    cCls  as{ [yield 1] = 0; static [yield 2] = 0; }
    yield 3;
}
async .function computedAwait() {
    class C { [await 1] = 0; static [await 2] = 0; }
    await 3;
}
function* generatorDefaults(value = class {
    field = function* () { yield 1; };
    static field = function* () { yield 2; };
    *method() { yield 3; }
    static { function* ;
    stat