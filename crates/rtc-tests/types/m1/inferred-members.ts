type Small = 1 | 2 | 3;
type Labeler = (value: Small) => string;

class Labels {
  label: Labeler = function (value) {
    switch (value) {
      case 1:
        return "one";
      case 2:
        return "two";
    }
  };
}

const complete: Labeler = function (value) {
  switch (value) {
    case 1:
      return "one";
    default:
      return "other";
  }
};

class Fixed {
  readonly kind = "fixed";
  readonly size = 1;
  constructor(readonly width = 2) {
    this.size = 5;
    this.width = 6;
  }
}

class Accessors {
  get count() {
    return 0;
  }
  set count(value: string) {}
  get size() {
    return 1;
  }
  set size(value) {}
}

export { Labels, complete, Fixed, Accessors };
