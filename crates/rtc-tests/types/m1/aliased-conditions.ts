type Shape = { kind: "circle"; radius: number } | { kind: "square"; side: number };

export function aliasedCondition(value: string | number | boolean): string | number {
  const isText = typeof value === "string";
  const isNumber = typeof value === "number";
  if (isText || isNumber) {
    return value;
  }
  const flag: boolean = value;
  return flag ? 1 : 0;
}

export function annotatedAlias(shape: Shape): number {
  const isCircle: boolean = shape.kind === "circle";
  if (isCircle) {
    return shape.radius;
  }
  return 0;
}

export function aliasedDiscriminant(shape: Shape): number {
  const kind = shape.kind;
  if (kind === "circle") {
    return shape.radius;
  }
  return shape.side;
}

export function destructuredDiscriminant(shape: Shape): number {
  const { kind } = shape;
  switch (kind) {
    case "circle":
      return shape.radius;
    case "square":
      return shape.side;
  }
}

export function reassigned(shape: Shape, other: Shape): number {
  const isCircle = shape.kind === "circle";
  shape = other;
  if (isCircle) {
    return shape.radius;
  }
  return 0;
}

export function mutableProperty(outer: { inner: Shape }): number {
  const isCircle = outer.inner.kind === "circle";
  if (isCircle) {
    return outer.inner.radius;
  }
  return 0;
}

export function readonlyProperty(outer: { readonly inner: Shape }): number {
  const isCircle = outer.inner.kind === "circle";
  if (isCircle) {
    return outer.inner.radius;
  }
  return 0;
}

export function element(pair: readonly [string | number]): string {
  const isText = typeof pair[0] === "string";
  if (isText) {
    return pair[0];
  }
  return "";
}

export function eitherSide(value: string | number | undefined): string | number {
  if (value === undefined || typeof value === "string") {
    return "";
  }
  return value;
}

export function nestedPath(holder: { shape: Shape }): number {
  if (holder.shape.kind === "circle") {
    return holder.shape.radius;
  }
  return holder.shape.side;
}

type Payload = { kind: "text"; body: string } | { kind: "count"; body: number };

export function destructuredParameter({ kind, body }: Payload): string {
  if (kind === "text") {
    return body;
  }
  return body.toFixed(0);
}

export function destructuredConst(payload: Payload): number {
  const { kind, body } = payload;
  if (kind === "count") {
    return body;
  }
  return body.length;
}

export function reassignedBinding({ kind, body }: Payload, other: string): string {
  body = other;
  if (kind === "text") {
    return body;
  }
  return "";
}

export function caught(): string {
  try {
    return "";
  } catch (error) {
    const isText = typeof error === "string";
    if (isText) {
      return error;
    }
  }
  try {
    return "";
  } catch (error) {
    const isText = typeof error === "string";
    error = 1;
    if (isText) {
      return error;
    }
  }
  return "";
}
