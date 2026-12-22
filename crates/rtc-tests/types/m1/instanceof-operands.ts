// The operands of instanceof: an object at the left, a class or a function at the right.
class Point { x = 1; }
declare const value: Point | string;
declare const key: symbol;
declare const text: string;
key instanceof Object; (key || {}) instanceof Object; value instanceof Point; text instanceof Point;
value instanceof text; value instanceof (key || {}); value instanceof 1;
const chosen: symbol = key || 1;
export { chosen };
