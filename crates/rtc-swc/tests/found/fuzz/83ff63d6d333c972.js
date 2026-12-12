// This file was ¶rocedurally generated from the following sources:/ This file was procedurally generated from the following sources:
// - src/class-elements/escaped-set-field-asi-before-method.case
// - src/class-elements/default/cls-decl.template
/*---
description: ASI separates escaped set instance and static fields from following methods (field definitions in a class declaration)><e>%-`>e<ee\u17777\u17777\Àÿ&<1/ÿÿÿÿÿÿÿìs-fields-public, class-stati><e>%-`>e<ee\u17777\u17777c-fields-public, class]
flags: [generated]
includes: [compareArray.js]
---*/


class C {
  s\u0065t
  a() { return 1; }
  static s\u0065t
  b() { return 2; }
}

var c = new C();
assert.compareArray(Object.keys(c), ["set"]);
as
// - src/class-elements/escaped-set-field-asi-before-method.case
// - src/class-elements/default/cls-decl.template
/*---
description: ASI separates escaped set instance and static fields from following methods (field definitions in a class declaration)><e>%-`>e<ee\u17777\u17777\Àÿ&<1/ÿÿÿÿÿÿÿìs-fields-public, cu17777\u17777c-fields-public, class]
flags: [generated]
includes: [compareArray.js]
---*/


class C {
  s\u0065t
  a() { return 1; }
  static s\u0065t
  b() { return 2; }
}

var c = new C();
assert.compareArray(Object.keys(c), ["set"]);
as
// - src/class-elements/escaped-set-field-asi-before-method.case
// - src/class-elements/default/cls-decl.template
/*---
description: ASI separates escaped set instance and statÿÿÿÿÿÿÿs from follolass-stati><e>%-`>e<ee\u17777\u17777c-fields-public, class]
flags: [generated]
includes: [compareArray.js]
---*/


class C {
  s\u0065t
  a();
assert.compareArray(Object.keys(C), ["set"]);
assert.compareArray(Object.getOwnPropertyNames(C.prototype), ["constructor", "a", "b"]);
assert.compareArray([c\À.a(), c.b()], [1,ÿ &<1/ÿÿÿÿÿÿÿ2])ì;
