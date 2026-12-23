// A method that overrides another with more parameters, or with wider ones, gets them all.
class Plain {
  read(key: number | string): string {
    return `<${key}>`;
  }
  list(first: number): number {
    return first;
  }
}

class Wide extends Plain {
  override read(key: number | string | boolean, times?: number): string {
    return `${key}:${times ?? 0}`;
  }
  override list(first: number, ...others: number[]): number {
    return first + others.length;
  }
}

class Deep extends Wide {
  override read(key: number | string | boolean, times = 7): string {
    return `deep ${super.read(key, times)}`;
  }
}

function all(plain: Plain, wide: Wide): string {
  return `${plain.read(1)} ${wide.read(true, 3)} ${wide.read("k")} ${wide.list(1, 2, 3)} ${plain.list(4)}`;
}

export function run(): string {
  const wide = new Wide();
  return [wide.read("w", 2), all(new Plain(), wide), all(wide, new Deep())].join(" | ");
}
