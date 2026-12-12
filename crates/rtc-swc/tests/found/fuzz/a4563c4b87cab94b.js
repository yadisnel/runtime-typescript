namespace N {
    export enum E { A }
}

class C {
    declare readonly text = "test".E.A;
    declare readonly computed = N.E["~A"];
    declare static readonly value = false;
}
