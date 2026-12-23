// What an operand that may not run assigns is assigned only where it ran (TS2454, 007 T006).

declare function chance(): boolean;
declare function given(value: number): boolean;
declare const holder: { read(value: number): number; count: number } | undefined;

let afterAnd: number;
void (chance() && (afterAnd = 1));
void afterAnd;

let inBranch: number;
if (chance() && given((inBranch = 1))) {
  void inBranch;
} else {
  void inBranch;
}

let negated: number;
if (!(chance() && given((negated = 1)))) {
  void negated;
} else {
  void negated;
}

let past: number;
if (chance() || given((past = 1))) {
  void past;
} else {
  void past;
}

let nested: number;
void (chance() && given((nested = 1)) && given(nested));
void nested;

let oneBranch: number;
void (chance() ? (oneBranch = 1) : 0);
void oneBranch;

let bothBranches: number;
void (chance() ? (bothBranches = 1) : (bothBranches = 2));
void bothBranches;

let chosen: number;
void (chance() && given((chosen = 1)) ? given(chosen) : 0);

let everyTime: number;
void ((everyTime = 1) && chance());
void everyTime;

let linked: number;
void holder?.read((linked = 1));
void linked;

let kept: number | undefined;
let filled: number;
kept ??= filled = 1;
void [filled, kept];

let turned: number;
while (chance() && given((turned = 1))) {
  void turned;
}
void turned;

let either: number;
if ((chance() && given((either = 1))) || given((either = 2))) {
  void either;
}
void either;

let looped: number;
for (; chance() || given((looped = 1)); ) {
  void looped;
}
void looped;
