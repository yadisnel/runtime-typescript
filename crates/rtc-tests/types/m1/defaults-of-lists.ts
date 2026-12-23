// Two export lists that each give the module a default (TS2528, 007 T006).

const first = 1;
const second = 2;

export { first as default };
export { second as default, first as other };
