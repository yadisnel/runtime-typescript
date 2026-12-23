// A default class conflicts with a default name before it, and so does the interface that joins the class (TS2323, 007 T006).

const value = 1;
export default value;
export default class Shape {}
export default interface Shape {
  size: number;
}
