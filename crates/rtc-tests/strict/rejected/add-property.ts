// milestone: M0
const point = { x: 1, y: 2 };
(point as { x: number; y: number; z?: number }).z = 3;
console.log(point.x);
