# Known differences

Each test of the official suite or of the corpus of rt whose errors are at other positions here, with its
cause. `cargo xtask tsc-agree` reads the first column. It fails when a difference has no row, and when a test
with a row agrees. The rows of the first table do not count for the 1 %, and those of the second do.

## By a decision

| Test | Cause |
| --- | --- |
| `conformance/controlFlow/controlFlowIfStatement` | `JSON.parse` returns `unknown` and not `any`, so its result is not assigned to another type before it is checked. |
| `conformance/jsdoc/tsNoCheckForTypescript` | No comment turns the checker off (`contracts/api-fmt-lint.md`), so the errors of a file with `@ts-nocheck` are reported. |
| `conformance/jsdoc/tsNoCheckForTypescriptComments1` | No comment turns the checker off (`contracts/api-fmt-lint.md`), so the errors of a file with `@ts-nocheck` are reported. |
| `conformance/jsdoc/tsNoCheckForTypescriptComments2` | No comment turns the checker off (`contracts/api-fmt-lint.md`), so the errors of a file with `@ts-nocheck` are reported. |
| `compiler/promiseTry` | No comment turns the checker off (`contracts/api-fmt-lint.md`), so the error on the line below a `@ts-expect-error` is reported. |
| `compiler/unusedImportWithSpread` | No comment turns the checker off (`contracts/api-fmt-lint.md`), so the error on the line below a `@ts-ignore` is reported. |
| `m1/optional-element-compound` | `held["count"] *= 2` reads a property that may be missing, which gives `NaN`. The official compiler rejects `held.count *= 2` and a read of `held["count"]`, but takes this form under `exactOptionalPropertyTypes`; rt rejects the three (TS2532). |
| `m1/growing-lets` | `let list;` assigned `{ list }` in a loop has a longer type at each turn. The official compiler gives it `{ list: undefined } \| undefined`, which is wrong from the second turn on; rt reports its declaration (TS7034). |
| `compiler/arrayDestructuringInSwitch1` | `operands[0]` of an `Expression[] \| [Expression]` may be `undefined` here, since the list may be empty. The official compiler takes the `undefined` away because the other member of the union has an element there (TS2345). |
| `compiler/intersectionsOfLargeUnions` | rt has no `ElementTagNameMap` of the DOM (`contracts/strict-rules.md`, `strict::missing-library`). |
| `compiler/isolatedModulesExportDeclarationType` | No comment turns the checker off (`contracts/api-fmt-lint.md`), so the error on the line below a `@ts-expect-error` is reported. |
| `compiler/modularizeLibrary_Dom.asynciterable` | rt has no `navigator` (`contracts/strict-rules.md`, `strict::missing-library`). |
| `compiler/modularizeLibrary_Worker.asynciterable` | rt has no `navigator` (`contracts/strict-rules.md`, `strict::missing-library`). |
| `compiler/noBundledEmitFromNodeModules` | A bare name is a dependency of `rt.toml` and never a folder of `node_modules`, so the import is refused. |
| `compiler/specialIntersectionsInMappedTypes` | `{}` is no type of a value (`contracts/strict-rules.md`, `strict::opaque-type`). `string & {}` is read as `string`, whose keys may be missing. |
| `conformance/types/mapped/mappedTypeConstraints2` | `Object.entries` of a type parameter gives values of type `unknown` and not `any`, so they are checked before they are used. |

## Defects of the checker

| Test | Cause |
| --- | --- |
| `compiler/baseExpressionTypeParameters` | After a base class whose expression names a type parameter of the class (TS2562), a static property that it inherits is reported as missing. |
| `compiler/blockScopedVariablesUseBeforeDef` | TS7024 is missing: a function whose result type depends on itself through a variable read before its declaration. |
| `compiler/capturedParametersInInitializers1` | TS2352 is missing: an assertion between two types that do not overlap, in the default value of a parameter. |
| `compiler/checkingObjectWithThisInNamePositionNoCrash` | TS7023 is missing: a method whose result type depends on itself through a computed name with `this`. |
| `compiler/constraintWithIndexedAccess` | TS2344 and TS2536 are missing at `DataFetchFns[T][T]`, whose second index may be no key of the type. |
| `compiler/crashInEmitTokenWithComment` | A computed key of a pattern over `{}` that the type does not have gives TS7031 at the name and not TS2537 at the key. |
| `compiler/distributiveConditionalTypeConstraints` | TS2322 is missing in a branch of a conditional type whose condition is `T extends Function`. |
| `compiler/inferenceUnionOfObjectsMappedContextualType` | A parameter whose type comes from a mapped type over a union of objects is reported as untyped (TS7006). |
| `compiler/intraBindingPatternReferences` | A function in the default value of a pattern, whose type the pattern gives, has its parameter reported as untyped (TS7006). |
| `compiler/keyofDoesntContainSymbols` | `keyof` of an object literal leaves out a key that is a symbol of the program, which rt refuses (`strict::symbol`). |
| `compiler/recursiveConditionalCrash4` | TS2589 is missing in one of the conditional types without an end. |
| `compiler/strictNullNotNullIndexTypeNoLib` | A default for the property of a `Readonly<P>` that the program declares, without a library, is reported as of another type (TS2322). |
| `conformance/es6/destructuring/iterableArrayPattern28` | A `Map` of mixed values given to a parameter with an array pattern is reported at the argument and again at the call that makes it. |
