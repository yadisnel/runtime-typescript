interface Props {
  icon?: string;
  nested?: {
    flag?: boolean;
  };
}

interface Outer {
  inner?: Props;
}

const direct: Props | number = { unknown: "x", icon: "a" };
const nested: Props | number = { nested: { other: "x" }, icon: "a" };
const deep: Outer | string = { inner: { unknown: "x", icon: "a" } };
const fine: Props | number = { icon: "a" };
const plain: Props | number = 3;

export { direct, nested, deep, fine, plain };
