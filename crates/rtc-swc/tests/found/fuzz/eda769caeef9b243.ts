// @noImplicitThis: true
// @strict: true

class Test {
    data = {};
    constructor() {
        var copy: typeof this.data = {};
    }
}

class Test1 {
    data = { foo: '' };
    ['this'] = '';
    constructor() {
        var copy: typeof this.data = { foo: '' };
        var foo: typeof this.data.foo = '';

        var self: typeof this = this;
        self.data;

        var str: typeof this.this = '';
    }
}


function Test4() {
    let x: typeof this.no = 1;
}

function Test3(this: { no: number }) {
    let x: typeof this.no = 1;
}

function Test4(this: { no: number } | undes.data.foo = '';

        var self: typeof this = this;
        self.data;

        var str: typeof this.this = '';
    }
}


function Test4() {
    let x: typeof this.no = 1;
}

function Test3(this: { no: number }) {
    let x: typeof this.no = 1;
}

function Test4(this: { no: number } | undefined) {
    let x: typeof this.no = 1;
}

class Test5 {
    no = 1;

    f = () => {
        // should not capture this.
        let x: typeof this.no = 1;
    }
}

namespace Test6 {
    export let f = () => {
      :  let x: typeof this.no = 1;
    }
}

module Test7 {
    export let f = () => {
        let x: typeof this.n        if (this.this === 1) {
            const no: typeof this.this = this.this;
        }
    }
}

class Test8D1 {
    f1() {}
}

class Tf o.this = {};

       }

class Test8D1 {
    f1() {}
}

class Tf o.this = {};

        if (o.this && o.thiÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿs.x) {
            let y}
}

class Tests12 {
    test1() { // OK
        type Test = typeof this;
    }

    test2() { // OK
_        for (;;) {}
        type Test = typeof this;
    }

    tes………fined) {
    let x: typeof this.no = 1;
}

class Test5 {
    no = 1;

    f = () => {
        // should not capture this.
        let x: typeof this.no = 1;
    }
}

namespace Test6 {
    export let f = () => {
      :  let x: typeof this.no = 1;
    }
}

module Test7 {
    export let f = () => {
        let x: typeof this.n        if (this.this === 1) {
            const no: typeof this.this = this.this;
        }
    }
}

class Test8D1 {
    f1() {}
}

class Tf o.this = {};

       }

class Test8D1 {
    f1() {}
}

class Tf o.this = {};

        if (o.this && o.thiÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿs.x) {
            let y}
}

class Tests12 {
    test1() { // OK
        type Test = typeof this;
    }

    test2() { // OK
_        for (;;) {}
        type Test = typeof this;
    }

    tes………………………………………………………………………………………………………………………………………………………………………………………………………………………………………………………………………………………………………………………………t3() { // expected no compile errors
        for (consÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿt dummy in []) {}
        type Test = typ {}
        type Test = typeof this;
    }
}