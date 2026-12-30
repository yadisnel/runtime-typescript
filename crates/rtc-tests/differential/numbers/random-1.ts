// Written by crates/rtc-tests/examples/random_numbers.rs with the seed 1.

function shown(values: number[]): string {
  return values.map((value) => (Object.is(value, -0) ? "-0" : String(value))).join(" ");
}

function f0(xs: number[]): string {
  let a = 1;
  let b = -1;
  let c = 9007199254740991;
  for (let i = 0; i < 9; i += 1) {
    a %= a;
    b++;
    if (b === (c >>> 0)) {
      a++;
    } else {
      a = Math.floor(i);
    }
  }
  if (a >= c) {
    for (let i = xs.length - 1; i > 0; i -= 2) {
      b %= (b * 9007199254740991);
      c += (0 + b);
      if (c > 1e-7) {
        c |= (xs[Math.abs(b) % 5] ?? 2147483647);
      } else {
        c--;
      }
    }
  } else {
    a -= (b >>> 25);
  }
  return shown([a, b, c]);
}

function f1(xs: number[]): string {
  let a = 1;
  let b = -1;
  let c = 2;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    c = i;
    a = a;
    a++;
  }
  c = (c + 3);
  return shown([a, b, c]);
}

function f2(xs: number[]): string {
  let a = 2;
  let b = 10;
  let c = 2147483647;
  for (let i = 0; i < xs.length; i++) {
    b = ((a / b) ^ c);
    a *= c;
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      b -= (0 << 0);
      a++;
      if (b !== b) {
        b = (i << 29);
      } else {
        c += (c >>> 0);
      }
    }
  }
  a += (xs[Math.abs(c) % 5] ?? -1);
  return shown([a, b, c]);
}

function f3(xs: number[]): string {
  let a = 10;
  let b = 3;
  let c = 10;
  for (let i = 0; i < 9; i += 1) {
    if (a > (a * a)) {
      c = a;
    } else {
      c = (Math.abs(9007199254740991) >>> 26);
    }
    if (c <= i) {
      a++;
    } else {
      for (let i = 8; i >= 0; i -= 1) {
        b--;
        b = 1;
        a = (i - a);
      }
    }
    if (a <= Math.sign(b)) {
      c--;
    } else {
      b = -2147483648;
    }
  }
  a = -3;
  return shown([a, b, c]);
}

function f4(xs: number[]): string {
  let a = 65536;
  let b = 9007199254740991;
  let c = 0;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    b--;
    if (a < i) {
      a = (xs[Math.abs(i) % 5] ?? 0.5);
    } else {
      c = c;
    }
    a = b;
  }
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    a = (10 | b);
    if (b >= i) {
      a += (xs[Math.abs(c) % 5] ?? -2147483648);
    } else {
      if (b !== (xs[Math.abs(-2147483648) % 5] ?? 3)) {
        c--;
      } else {
        c = c;
      }
    }
    if (b <= 65536) {
      a &= (c << 20);
    } else {
      if (b <= i) {
        a--;
      } else {
        c += (c * c);
      }
    }
  }
  return shown([a, b, c]);
}

function f5(xs: number[]): string {
  let a = 255;
  let b = 0.5;
  let c = 1;
  for (let i = 0; i < 9; i += 1) {
    b = -3;
    if (a !== (a / a)) {
      c++;
    } else {
      c = ((i >> 1) + (i - -2147483648));
    }
    a--;
  }
  a = a;
  return shown([a, b, c]);
}

function f6(xs: number[]): string {
  let a = 0.5;
  let b = -3;
  let c = 1e-7;
  for (let i = 0; i < 4; i += 0.5) {
    a &= 4294967295;
    b = ((a * c) / c);
    for (let i = 0; i < 4; i += 0.5) {
      if (a < -2147483648) {
        b = i;
      } else {
        b = ((xs[Math.abs(3) % 5] ?? 7) << 32);
      }
      b++;
    }
  }
  c--;
  return shown([a, b, c]);
}

function f7(xs: number[]): string {
  let a = 9007199254740991;
  let b = -3;
  let c = -2147483648;
  for (let i = -4; i < 12; i += 3) {
    a &= Math.trunc(a);
    b = i;
    a = i;
  }
  c &= a;
  return shown([a, b, c]);
}

function f8(xs: number[]): string {
  let a = -3;
  let b = -2147483648;
  let c = 10;
  for (let i = -4; i < 12; i += 3) {
    for (let i = xs.length - 1; i > 0; i -= 2) {
      b = (i << 17);
      b = (1e-7 | 0.5);
      b = 0.5;
    }
    a--;
    b &= (a * c);
  }
  c++;
  return shown([a, b, c]);
}

function f9(xs: number[]): string {
  let a = 0;
  let b = 10;
  let c = 0.5;
  for (let i = 0; i < 9; i += 1) {
    b = c;
    b = (7 / (3 & c));
    if (a < (xs[Math.abs(3) % 5] ?? 3)) {
      for (let i = xs.length - 1; i > 0; i -= 2) {
        b = -3;
        a %= Math.sign(a);
        b = c;
      }
    } else {
      for (let i = -4; i < 12; i += 3) {
        a = ((c + a) * i);
      }
    }
  }
  b -= (a + b);
  return shown([a, b, c]);
}

function f10(xs: number[]): string {
  let a = 1e-7;
  let b = -1;
  let c = 4294967295;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    for (let i = xs.length - 1; i > 0; i -= 2) {
      c |= (c >> 13);
      for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
        c = c;
        a &= (c >>> 10);
      }
    }
    c -= i;
    if (b > (b * i)) {
      if (b < i) {
        c = Math.floor(i);
      } else {
        b %= Math.abs(3);
      }
    } else {
      b = i;
    }
  }
  if (c <= (a << 32)) {
    a = (c * (c >>> 28));
  } else {
    for (let i = 0; i < 4; i += 0.5) {
      c--;
    }
  }
  return shown([a, b, c]);
}

function f11(xs: number[]): string {
  let a = 0.5;
  let b = -3;
  let c = 255;
  for (let i = -4; i < 12; i += 3) {
    a = i;
    if (b >= i) {
      a *= i;
    } else {
      if (b >= a) {
        c++;
      } else {
        b |= c;
      }
    }
    b = (2 * -1);
  }
  for (let i = 0; i < 9; i += 1) {
    c &= a;
  }
  return shown([a, b, c]);
}

function f12(xs: number[]): string {
  let a = -1;
  let b = 9007199254740991;
  let c = 0.5;
  for (let i = 0; i < 9; i += 1) {
    for (let i = 0; i < xs.length; i++) {
      for (let i = 0; i < xs.length; i++) {
        a = 0.5;
        a = (i * 255);
        b *= (a >> 18);
      }
    }
    b = (b >>> 25);
    a--;
  }
  for (let i = xs.length - 1; i > 0; i -= 2) {
    c--;
  }
  return shown([a, b, c]);
}

function f13(xs: number[]): string {
  let a = 1e-7;
  let b = 0;
  let c = 65536;
  for (let i = -4; i < 12; i += 3) {
    a %= i;
    a++;
    a++;
  }
  a |= Math.floor(-2147483648);
  return shown([a, b, c]);
}

function f14(xs: number[]): string {
  let a = 2147483647;
  let b = 3;
  let c = 2;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    a++;
    b++;
    b -= Math.ceil(i);
  }
  c--;
  return shown([a, b, c]);
}

function f15(xs: number[]): string {
  let a = 4294967295;
  let b = 3;
  let c = 7;
  for (let i = 8; i >= 0; i -= 1) {
    if (c <= 1e-7) {
      c = (Math.abs(b) - (i | 1));
    } else {
      c++;
    }
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      if (c >= Math.round(b)) {
        b = Math.round(b);
      } else {
        c %= (b ^ c);
      }
      if (c !== a) {
        c++;
      } else {
        b = (Math.sign(i) / (-1 ^ c));
      }
      for (let i = xs.length - 1; i > 0; i -= 2) {
        b = ((xs[Math.abs(b) % 5] ?? 1) + (xs[Math.abs(0.5) % 5] ?? 3));
        b = (Math.sign(a) & (a % a));
        c *= a;
      }
    }
    c = (2 >>> 31);
  }
  if (c === b) {
    a += b;
  } else {
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      for (let i = -4; i < 12; i += 3) {
        c = -(Math.ceil(c));
        a *= a;
        a = (xs[Math.abs(i) % 5] ?? 10);
      }
    }
  }
  return shown([a, b, c]);
}

function f16(xs: number[]): string {
  let a = 7;
  let b = 2;
  let c = 3;
  for (let i = 0; i < 9; i += 1) {
    b = (xs[Math.abs((b ^ 2)) % 5] ?? 0);
    c--;
    a = (xs[Math.abs(a) % 5] ?? 10);
  }
  b = b;
  return shown([a, b, c]);
}

function f17(xs: number[]): string {
  let a = 4294967295;
  let b = -2147483648;
  let c = 3;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    b |= (4294967295 & b);
    b *= a;
    if (b > (c % 9007199254740991)) {
      b &= -1;
    } else {
      c++;
    }
  }
  for (let i = 8; i >= 0; i -= 1) {
    c = a;
    c = (xs[Math.abs((xs[Math.abs(b) % 5] ?? -1)) % 5] ?? 2147483647);
    if (b >= c) {
      for (let i = -4; i < 12; i += 3) {
        a = Math.ceil(i);
      }
    } else {
      if (c >= (xs[Math.abs(a) % 5] ?? 65536)) {
        a++;
      } else {
        b--;
      }
    }
  }
  return shown([a, b, c]);
}

function f18(xs: number[]): string {
  let a = 7;
  let b = -2147483648;
  let c = 255;
  for (let i = -4; i < 12; i += 3) {
    if (b <= (xs[Math.abs(65536) % 5] ?? 0.5)) {
      a--;
    } else {
      b = b;
    }
    if (b !== (c >> 8)) {
      b = (a >>> 28);
    } else {
      for (let i = xs.length - 1; i > 0; i -= 2) {
        c++;
      }
    }
    a--;
  }
  a += Math.abs(255);
  return shown([a, b, c]);
}

function f19(xs: number[]): string {
  let a = 1;
  let b = 9007199254740991;
  let c = 7;
  for (let i = 0; i < 9; i += 1) {
    a |= (xs[Math.abs(b) % 5] ?? 0);
    c = 4294967295;
    a++;
  }
  b--;
  return shown([a, b, c]);
}

function f20(xs: number[]): string {
  let a = 1e-7;
  let b = -3;
  let c = 1e-7;
  for (let i = 0; i < 9; i += 1) {
    c--;
    if (a <= a) {
      a = 2147483647;
    } else {
      a--;
    }
    if (a > (xs[Math.abs(a) % 5] ?? 0)) {
      c *= a;
    } else {
      b = c;
    }
  }
  b &= (xs[Math.abs(c) % 5] ?? 3);
  return shown([a, b, c]);
}

function f21(xs: number[]): string {
  let a = 9007199254740991;
  let b = 255;
  let c = 4294967295;
  for (let i = 0; i < xs.length; i++) {
    c |= 9007199254740991;
    b++;
    c = 1e-7;
  }
  a = Math.trunc(Math.floor(4294967295));
  return shown([a, b, c]);
}

function f22(xs: number[]): string {
  let a = 1;
  let b = 9007199254740991;
  let c = 255;
  for (let i = 0; i < xs.length; i++) {
    if (b <= 0.5) {
      for (let i = 0; i < xs.length; i++) {
        b = a;
        b = (a + (xs[Math.abs(c) % 5] ?? 10));
      }
    } else {
      b = Math.round((i + 4294967295));
    }
    c = b;
    b++;
  }
  for (let i = 0; i < 4; i += 0.5) {
    b--;
  }
  return shown([a, b, c]);
}

function f23(xs: number[]): string {
  let a = -3;
  let b = 2;
  let c = 2147483647;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      if (b < (i + i)) {
        c--;
      } else {
        b |= c;
      }
    }
    for (let i = 0; i < xs.length; i++) {
      b--;
    }
    if (c >= (xs[Math.abs(b) % 5] ?? 1)) {
      for (let i = 8; i >= 0; i -= 1) {
        a++;
      }
    } else {
      if (b !== c) {
        a = Math.sign(c);
      } else {
        a = i;
      }
    }
  }
  for (let i = -4; i < 12; i += 3) {
    c++;
    b -= b;
  }
  return shown([a, b, c]);
}

function f24(xs: number[]): string {
  let a = 0.5;
  let b = 10;
  let c = 4294967295;
  for (let i = 0; i < 4; i += 0.5) {
    b = 7;
    c++;
    a = Math.round(c);
  }
  for (let i = -4; i < 12; i += 3) {
    c = ((c & b) >>> 2);
  }
  return shown([a, b, c]);
}

function f25(xs: number[]): string {
  let a = 1e-7;
  let b = 0.5;
  let c = 10;
  for (let i = 8; i >= 0; i -= 1) {
    a = 2147483647;
    a++;
    if (b <= (xs[Math.abs(b) % 5] ?? 10)) {
      a = (xs[Math.abs(i) % 5] ?? 10);
    } else {
      a++;
    }
  }
  b++;
  return shown([a, b, c]);
}

function f26(xs: number[]): string {
  let a = 2;
  let b = 1;
  let c = 9007199254740991;
  for (let i = 0; i < 4; i += 0.5) {
    c = i;
    if (c === b) {
      for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
        c = i;
        c++;
      }
    } else {
      b++;
    }
    if (a >= (xs[Math.abs(a) % 5] ?? 3)) {
      c &= (b >> 33);
    } else {
      for (let i = 0; i < xs.length; i++) {
        c -= (a | b);
        b *= b;
        b = 3;
      }
    }
  }
  if (c >= (b << 25)) {
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      a |= c;
      for (let i = 0; i < xs.length; i++) {
        b = 1;
        b = (xs[Math.abs((xs[Math.abs(i) % 5] ?? 2147483647)) % 5] ?? -1);
        a--;
      }
      a = (c >> 9);
    }
  } else {
    c++;
  }
  return shown([a, b, c]);
}

function f27(xs: number[]): string {
  let a = 3;
  let b = 0;
  let c = 10;
  for (let i = 0; i < 9; i += 1) {
    a = i;
    if (c >= i) {
      b = (i << 25);
    } else {
      b++;
    }
    b = (2147483647 >> 27);
  }
  c = b;
  return shown([a, b, c]);
}

function f28(xs: number[]): string {
  let a = 2;
  let b = 0;
  let c = 1e-7;
  for (let i = 0; i < 4; i += 0.5) {
    for (let i = -4; i < 12; i += 3) {
      for (let i = 8; i >= 0; i -= 1) {
        a = ((xs[Math.abs(c) % 5] ?? 255) | (xs[Math.abs(1) % 5] ?? 255));
        a = 0;
      }
      a %= (b + c);
    }
    c++;
    b = c;
  }
  c++;
  return shown([a, b, c]);
}

function f29(xs: number[]): string {
  let a = 4294967295;
  let b = 1;
  let c = 255;
  for (let i = 0; i < 4; i += 0.5) {
    a |= c;
    b = (b - a);
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      for (let i = 8; i >= 0; i -= 1) {
        a &= (i + i);
        a--;
      }
      if (b === -(i)) {
        c = a;
      } else {
        c++;
      }
      a = ((xs[Math.abs(i) % 5] ?? 1e-7) - (i * -3));
    }
  }
  for (let i = xs.length - 1; i > 0; i -= 2) {
    if (a >= i) {
      if (a <= Math.floor(-2147483648)) {
        b = (xs[Math.abs(i) % 5] ?? 4294967295);
      } else {
        c -= 1e-7;
      }
    } else {
      for (let i = xs.length - 1; i > 0; i -= 2) {
        c = Math.sign(b);
      }
    }
    a++;
  }
  return shown([a, b, c]);
}

function f30(xs: number[]): string {
  let a = 7;
  let b = 65536;
  let c = 7;
  for (let i = 0; i < 4; i += 0.5) {
    for (let i = 0; i < 9; i += 1) {
      b++;
      a = (a + -1);
      if (a > 0) {
        a |= a;
      } else {
        c %= Math.trunc(b);
      }
    }
    for (let i = -4; i < 12; i += 3) {
      if (b === (xs[Math.abs(255) % 5] ?? -2147483648)) {
        c--;
      } else {
        a--;
      }
    }
    a = (xs[Math.abs((xs[Math.abs(b) % 5] ?? 10)) % 5] ?? 4294967295);
  }
  if (c === b) {
    b = (b >> 27);
  } else {
    b = a;
  }
  return shown([a, b, c]);
}

function f31(xs: number[]): string {
  let a = 1e-7;
  let b = -3;
  let c = 10;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    c &= -1;
    b *= (9007199254740991 ^ i);
    c &= (xs[Math.abs(c) % 5] ?? 1);
  }
  b -= 7;
  return shown([a, b, c]);
}

function f32(xs: number[]): string {
  let a = 0.5;
  let b = 1e-7;
  let c = 0.5;
  for (let i = 0; i < 4; i += 0.5) {
    a = -(Math.ceil(i));
    c -= Math.round(b);
    a &= 3;
  }
  for (let i = 0; i < xs.length; i++) {
    c = i;
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      a--;
      a = a;
    }
  }
  return shown([a, b, c]);
}

function f33(xs: number[]): string {
  let a = 255;
  let b = 2147483647;
  let c = 2147483647;
  for (let i = 0; i < 9; i += 1) {
    b = Math.sign(Math.sign(b));
    a = 2147483647;
    a--;
  }
  for (let i = 8; i >= 0; i -= 1) {
    c = (xs[Math.abs((c >>> 8)) % 5] ?? 3);
    a--;
    c = b;
  }
  return shown([a, b, c]);
}

function f34(xs: number[]): string {
  let a = 7;
  let b = 1;
  let c = 7;
  for (let i = 8; i >= 0; i -= 1) {
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      if (a === 1) {
        a = (c << 22);
      } else {
        a = i;
      }
      b++;
      for (let i = 8; i >= 0; i -= 1) {
        c = (xs[Math.abs((b - c)) % 5] ?? 10);
        c--;
      }
    }
    b %= (255 * 1e-7);
    b -= c;
  }
  b *= a;
  return shown([a, b, c]);
}

function f35(xs: number[]): string {
  let a = 10;
  let b = 1;
  let c = 1;
  for (let i = 0; i < 4; i += 0.5) {
    b = i;
    c -= b;
    b = i;
  }
  for (let i = -4; i < 12; i += 3) {
    for (let i = 0; i < xs.length; i++) {
      b = a;
    }
    c *= c;
  }
  return shown([a, b, c]);
}

function f36(xs: number[]): string {
  let a = 0;
  let b = 1;
  let c = -2147483648;
  for (let i = 8; i >= 0; i -= 1) {
    b = Math.floor((b + -3));
    c = c;
    a = a;
  }
  a = (9007199254740991 << 16);
  return shown([a, b, c]);
}

function f37(xs: number[]): string {
  let a = -3;
  let b = 0.5;
  let c = 10;
  for (let i = 0; i < 4; i += 0.5) {
    c = Math.trunc((a - a));
    b = (0.5 | (4294967295 & i));
    if (b <= (-2147483648 - b)) {
      a++;
    } else {
      b--;
    }
  }
  for (let i = 0; i < 4; i += 0.5) {
    b++;
    a++;
  }
  return shown([a, b, c]);
}

function f38(xs: number[]): string {
  let a = 9007199254740991;
  let b = -1;
  let c = 9007199254740991;
  for (let i = 0; i < 9; i += 1) {
    a = b;
    for (let i = 8; i >= 0; i -= 1) {
      for (let i = 8; i >= 0; i -= 1) {
        a = ((2 ^ 2) - b);
        a = ((xs[Math.abs(i) % 5] ?? -2147483648) >> 21);
        c--;
      }
      a--;
      b++;
    }
    c = -(c);
  }
  b++;
  return shown([a, b, c]);
}

function f39(xs: number[]): string {
  let a = 65536;
  let b = -1;
  let c = 65536;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    if (a >= (xs[Math.abs(a) % 5] ?? 0.5)) {
      c--;
    } else {
      if (c <= a) {
        c--;
      } else {
        a = (i + (i & -1));
      }
    }
    a %= (a >> 9);
    a = i;
  }
  b--;
  return shown([a, b, c]);
}

export function run(): string {
  const xs = [3, -7, 0.25, 4294967296, 12];
  return [
    f0(xs),
    f1(xs),
    f2(xs),
    f3(xs),
    f4(xs),
    f5(xs),
    f6(xs),
    f7(xs),
    f8(xs),
    f9(xs),
    f10(xs),
    f11(xs),
    f12(xs),
    f13(xs),
    f14(xs),
    f15(xs),
    f16(xs),
    f17(xs),
    f18(xs),
    f19(xs),
    f20(xs),
    f21(xs),
    f22(xs),
    f23(xs),
    f24(xs),
    f25(xs),
    f26(xs),
    f27(xs),
    f28(xs),
    f29(xs),
    f30(xs),
    f31(xs),
    f32(xs),
    f33(xs),
    f34(xs),
    f35(xs),
    f36(xs),
    f37(xs),
    f38(xs),
    f39(xs),
  ].join("\n");
}

console.log(run());
