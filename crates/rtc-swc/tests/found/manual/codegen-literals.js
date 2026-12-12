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
