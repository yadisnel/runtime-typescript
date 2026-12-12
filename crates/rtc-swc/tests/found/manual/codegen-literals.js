// Templates with escaped newlines in every spelling, numbers that are not finite, regular expressions after < and /,
// and text outside ASCII, for the printer's options.
const t1 = `a\nb\x0ac\x0Ad\u000ae\u000Af\u{a}g\u{A}h\u{00a}i\u{000A}j\u{1}k\u{ab}`;
const t2 = tag`raw\x0a${t1}\u{0a}`;
const n1 = 1e400 .toString();
const n2 = (-1e400).valueOf();
const n3 = 1e999 in o;
const n4 = typeof 1e400;
const n5 = - -1;
const n6 = -(-1);
const n7 = +-1;
const n8 = - - -x;
const r1 = a < /script>/;
const r2 = a << /SCRIPT/i;
const r3 = a < /scrip/;
const r4 = a / /re/;
const r5 = a / /re/g;
const s1 = "\u{1F600} é     \0 \x00 \x7f";
const s2 = 'quote " and \' in one';
const id\u{61} = 1;
const b = 2;
const 𝑥 = 3;
const o2 = { "\u{1F600}": 1, "a-b": 2, 0x10: 3, 1e3: 4, "constructor": 5 };
const h1 = "a<!--b";
const h2 = "x-->y";
const h3 = "</script><\/SCRIPT></Script >";
const h4 = '<!-- </script -->';
const c1 = "\x01\x08\x0b\x0c\x0e\x1f\x7f\x80\x85\x9f\xa0\xad";
const c2 = "\u0000\u0007\u001b\u0085 ؜​‎﻿￿";
const c3 = "éé\u{10FFFF}\u{1F600}" + 'ü' + `\u{2028}`;
const k1 = { "\x01": 1, "\u0085": 2, "é": 3 };
class B extends 1e999 {}
(1e999)();
1e999 .x;
