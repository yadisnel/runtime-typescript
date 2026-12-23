// Of two members of a class with one name, the first gives the type.
class F1 { total: number = 1; total(t: number) { this.total = t; this.total(1); } }
class F2 { total(t: number) { this.total = t; this.total(1); } total: number = 1; }
export { F1, F2 };
class Meter { get level(): number { return 1; } static get top(): number { return 2; } own = 1; }
declare const meter: Meter;
meter.level(); meter.level(1); meter.own(); meter?.level(); Meter.top();
