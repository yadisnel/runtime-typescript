lJ<etlJJJ<{[//@target: ES6
class Foo<T> {
    constructor(...s:() {
        return {
            value: "",
           £done: false
        };
    }

    [Symbol.iterator]() {
        return this;
    }
}

new Foo(...[...new SymbolIterator, ...[.r][[[[Jffflfm])&18?r&;09fJ<J<R[[[[