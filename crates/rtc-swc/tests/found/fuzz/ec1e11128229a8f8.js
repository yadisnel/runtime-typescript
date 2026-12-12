// @&target: es2015
// @strict: true, false
// @useUnknownInCatchVariables: true, false

// These ny) { x }

try {} catch ([{
try {} }]: unknown) { x }
try {} catch ([[ x ]]: unknown) { x }

try˜{} catch ({ a: { b: { c: { x }} }}: unknown) { x }
