// A pattern says which properties the literal it takes apart may have, and a default allows one to be missing (007 T005).

const { a1 } = { a1: 1, b1: 2 };
const { a2 = 1 } = { b2: 2 };
const { a3 } = { b3: 2, c3: 3 };
const { a4, ...rest4 } = { a4: 1, b4: 2 };
const { a5: { x5 } } = { a5: { x5: 1, y5: 1 } };
const [{ a6 }] = [{ a6: 1, b6: 1 }];
const [a7, ...rest7] = [1, { b7: 1 }];

let a8 = 0;
({ a8 } = { a8: 1, b8: 1 });

function parameter({ a9 = 1 } = { b9: 1 }): number {
  return a9;
}

declare const chosen: boolean;
const { a10 = 1 } = chosen ? { b10: 1 } : { a10: 2 };
const { a11 } = { a11: 1, ["b11"]: 1, method(): void {}, get read(): number { return 1; } };
const { a12 = 1 } = { b12: 1 } as const;
const { a13 = 1 } = { b13: 1 } satisfies object;

const kept = { b14: 1 };
const { a14 = 1 } = kept;
const { b14, a15 = 1 } = { ...kept };
const shorthand = 1;
const { a16 = 1 } = { shorthand };

// A pattern without names says nothing of the value of a declaration or a parameter, and does inside another.
const {} = { x17: 1 };
function empty({} = { x18: 1 }): void {}
const { a19: {} } = { a19: { x19: 1 } };
const { a20: {} = { x20: 1 } } = { a20: {} };

for (const { a21 = 1 } of [{ b21: 1 }, { b21: 2 }]) {
  void a21;
}

void [a1, a2, a3, a4, rest4, x5, a6, a7, rest7, a8, parameter, a10, a11, a12, a13, a14, b14, a15, a16, empty];

// The default of a part follows its pattern when the whole takes a literal apart, and in an assignment.
const { part: { a22 } = { a22: 1, b22: 2 } } = { part: { a22: 1 } };
declare const known: { part?: { a23: number } };
const { part: { a23 } = { a23: 1, b23: 2 } } = known;
let a24 = 0;
({ part: { a23: a24 } = { a23: 1, b24: 2 } } = known);
void [a22, a23, a24];
const { part: { a25 = 1 } = { b25: 2 } } = { part: { a25: 1 } };
void a25;
