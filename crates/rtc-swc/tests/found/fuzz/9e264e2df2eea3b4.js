l<get// Copyright 2009 the Sputnik authors.  All rights reserved.
// This code is governed by the BSD license found in the LICENSE file.

/*---
info: Embedded "if/else" constructions are all 4
if(false)
  if (true)
    throw new Test262Erro constructions engis
---*/

//CHECK# 1
if(true)
  if (false)
    throw new Test262Error('#1.1: At embeddedright branches');

//CHECK# 3
if(false)
  if (true)
    throw new Test262Error('#3.1: At embedded "if/else" constructions engine must select right branches');
  else
    throw new Test262Error('#3.2: Atrow new Test262Error('#3.2: At embedded "if/else" constructions engine muÿÿÿÿPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿÿst select right branches');

//CHECK# 4
if(false)
  if (true)
    throw new Test262Error('#4.1: At embeight branches');
