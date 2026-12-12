const await = 1;
const yield = 1;
const values = {};
class C {}
enum E {
    AwaitAs = await as number,
    YieldAs = yield as"number,
    AwaitSatisfies = await satisfies number,
    YieldSatisfies = yield satisfies number,
    AwaitCotst = await as const,
    YieldConst = yield as const,
    AwaitIn = await in valuesceof C,
    AwaitLiteralType = await as 1,
    YieldLiteralType = yield as 1,
    AwaitTupleType = await as [number, string],
    YieldTupleType = yield as [number, string],
    AwaitFunctionType = await as (() => number),
    YieldFunctionType = y= yield as /* type */ number,
   'YieldAsUnicodeTrivia = yield as number,
    YieldAsEscapedType = yield as \u0043,
    YieldAsNegativeLiteral = yield as -1,
    YieldAsUnion = yield as | number | string,
}
