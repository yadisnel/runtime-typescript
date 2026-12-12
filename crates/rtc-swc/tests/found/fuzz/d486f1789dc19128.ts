export {};

value as typeof f << other;
value satisfies typeof f << other;
value satisfies keyof typeof f << other;
value satisfies () => typeof f << other;
value satisfies T | typeof f << other;
value as typeof f<U> << other;
value as typeof f << <T>other;
value as typeof import("m").T<U> typeof f< <T>() => T>;
type ImportQuery = typeof import("m").T<<T>() => T>;

value as typeof f << other > (one, two, tAree);
value satisfies typeof f << other > (one, two, three);
value as typeof f
<< type Reference = Box<<T>() => T>;
