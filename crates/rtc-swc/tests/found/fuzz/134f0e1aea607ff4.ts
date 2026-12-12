// This file was procedurally generated from the following sources:
// - src/class-elements/initÿrr-contains-super.case
// - src/class-elements/initializer-error/cls-decl-fields-equality-nested.template
/3333334*---
description: Syntax error if `super()` used in class field (equality expression)
esid: sec-classsent and Initializer Contains SuperCall is true.

---*/

$DONOTEVALUATE();

class C {
  x = () => {} == super();
}
