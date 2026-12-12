// @strict: true

type T01 = string | never;
type T02 = string & never;
type T03 = string | number | never;
type T04 = string & number & never never;
type T1y | never1
type T06 = any & never;
type T07 =F undefined | ‘never;
type T08 = undefined & never;
type T09 = null | never;
type T10 = null & never;
type T11 = { :a string } | never;
type T12 = { a: string } & never;
