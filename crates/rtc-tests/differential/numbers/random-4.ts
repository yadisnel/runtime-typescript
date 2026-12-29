// Written by crates/rtc-tests/examples/random_numbers.rs with the seed 4.

function shown(values: number[]): string {
  return values.map((value) => (Object.is(value, -0) ? "-0" : String(value))).join(" ");
}

function f0(xs: number[]): string {
  let a = 65536;
  let b = 0;
  let c = 1e-7;
  for (let i = 8; i >= 0; i -= 1) {
    b = (xs[Math.abs((i >> 32)) % 5] ?? 255);
    if (c >= (c & b)) {
      for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
        b++;
        a |= Math.sign(i);
      }
    } else {
      b = Math.trunc((xs[Math.abs(i) % 5] ?? 65536));
    }
    for (let i = -4; i < 12; i += 3) {
      if (a === i) {
        c++;
      } else {
        c--;
      }
    }
  }
  if (c === (xs[Math.abs(7) % 5] ?? 0)) {
    c--;
  } else {
    for (let i = 0; i < 4; i += 0.5) {
      a = a;
      if (b >= (1 >> 10)) {
        b |= 9007199254740991;
      } else {
        c = i;
      }
      a = a;
    }
  }
  return shown([a, b, c]);
}

function f1(xs: number[]): string {
  let a = 4294967295;
  let b = 255;
  let c = 2;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      if (a === Math.round(b)) {
        a--;
      } else {
        c = (-2147483648 ^ (xs[Math.abs(b) % 5] ?? 2));
      }
      a = b;
    }
    a %= (b << 23);
    b = (a >> 5);
  }
  for (let i = -4; i < 12; i += 3) {
    a = 2147483647;
    b = (xs[Math.abs((-2147483648 + -1)) % 5] ?? -2147483648);
    c = ((a * -2147483648) >>> 13);
  }
  return shown([a, b, c]);
}

function f2(xs: number[]): string {
  let a = -3;
  let b = 0.5;
  let c = 9007199254740991;
  for (let i = -4; i < 12; i += 3) {
    for (let i = 0; i < 9; i += 1) {
      c++;
      for (let i = xs.length - 1; i > 0; i -= 2) {
        b++;
        b &= (a << 26);
        b = (xs[Math.abs(-1) % 5] ?? 9007199254740991);
      }
    }
    c *= b;
    c *= Math.round(a);
  }
  b = (10 + c);
  return shown([a, b, c]);
}

function f3(xs: number[]): string {
  let a = 1;
  let b = -3;
  let c = 3;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    b--;
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      b++;
    }
    a = 2;
  }
  b = a;
  return shown([a, b, c]);
}

function f4(xs: number[]): string {
  let a = 1e-7;
  let b = 1e-7;
  let c = 7;
  for (let i = -4; i < 12; i += 3) {
    b++;
    a |= (i >> 10);
    b = i;
  }
  a |= b;
  return shown([a, b, c]);
}

function f5(xs: number[]): string {
  let a = -1;
  let b = 255;
  let c = 4294967295;
  for (let i = 0; i < xs.length; i++) {
    c = (-(c) + i);
    a--;
    if (c <= (xs[Math.abs(i) % 5] ?? 0.5)) {
      for (let i = -4; i < 12; i += 3) {
        a |= a;
        b = (b + -(i));
        c--;
      }
    } else {
      a--;
    }
  }
  if (b < (xs[Math.abs(c) % 5] ?? 10)) {
    a--;
  } else {
    for (let i = 0; i < xs.length; i++) {
      if (a > Math.round(c)) {
        c &= Math.round(c);
      } else {
        c %= i;
      }
      a = (xs[Math.abs(-2147483648) % 5] ?? 7);
      if (b >= (b >> 24)) {
        b = 4294967295;
      } else {
        a %= i;
      }
    }
  }
  return shown([a, b, c]);
}

function f6(xs: number[]): string {
  let a = 3;
  let b = 65536;
  let c = -1;
  for (let i = -4; i < 12; i += 3) {
    c = Math.sign((xs[Math.abs(b) % 5] ?? -3));
    for (let i = 0; i < 9; i += 1) {
      c = c;
    }
    if (a < c) {
      for (let i = 0; i < 4; i += 0.5) {
        b = b;
        c = (c / (b >> 33));
      }
    } else {
      c %= a;
    }
  }
  for (let i = -4; i < 12; i += 3) {
    a = Math.floor(c);
    a = 255;
    c = Math.ceil((xs[Math.abs(65536) % 5] ?? 9007199254740991));
  }
  return shown([a, b, c]);
}

function f7(xs: number[]): string {
  let a = 0;
  let b = -1;
  let c = 255;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    a = (i & 255);
    c |= i;
    if (a >= i) {
      b--;
    } else {
      a %= (b + 1e-7);
    }
  }
  a |= c;
  return shown([a, b, c]);
}

function f8(xs: number[]): string {
  let a = -2147483648;
  let b = -3;
  let c = 65536;
  for (let i = 0; i < 4; i += 0.5) {
    a = i;
    for (let i = 8; i >= 0; i -= 1) {
      a = (i | (b - b));
      if (b > (1 + a)) {
        b *= b;
      } else {
        a &= 3;
      }
    }
    a = -3;
  }
  for (let i = 0; i < 9; i += 1) {
    for (let i = 0; i < 9; i += 1) {
      for (let i = -4; i < 12; i += 3) {
        b = i;
        c++;
        b |= i;
      }
      for (let i = 0; i < 4; i += 0.5) {
        c = (Math.abs(2147483647) % c);
        b |= (xs[Math.abs(i) % 5] ?? 0.5);
      }
    }
    a = (Math.floor(b) >>> 3);
    a = Math.ceil((a >>> 32));
  }
  return shown([a, b, c]);
}

function f9(xs: number[]): string {
  let a = -3;
  let b = 255;
  let c = -1;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    a = i;
    if (b > c) {
      for (let i = 0; i < xs.length; i++) {
        c = ((b + b) - (i >>> 15));
      }
    } else {
      b = ((i & -1) << 29);
    }
    if (b <= Math.floor(1e-7)) {
      a = a;
    } else {
      a *= Math.trunc(255);
    }
  }
  if (c !== a) {
    b *= c;
  } else {
    c = a;
  }
  return shown([a, b, c]);
}

function f10(xs: number[]): string {
  let a = 1e-7;
  let b = 255;
  let c = 7;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    c = Math.trunc((b | 0.5));
    a *= (xs[Math.abs(i) % 5] ?? 9007199254740991);
    c = ((9007199254740991 - a) * (xs[Math.abs(c) % 5] ?? 0));
  }
  if (c !== (b / a)) {
    b = c;
  } else {
    c |= Math.sign(c);
  }
  return shown([a, b, c]);
}

function f11(xs: number[]): string {
  let a = 2147483647;
  let b = 0.5;
  let c = -2147483648;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    c = (a >>> 14);
    for (let i = 8; i >= 0; i -= 1) {
      c = (a * (a | i));
    }
    a &= i;
  }
  b = b;
  return shown([a, b, c]);
}

function f12(xs: number[]): string {
  let a = 2;
  let b = 255;
  let c = 1;
  for (let i = 8; i >= 0; i -= 1) {
    b = 9007199254740991;
    b = a;
    b %= i;
  }
  b--;
  return shown([a, b, c]);
}

function f13(xs: number[]): string {
  let a = 2;
  let b = 65536;
  let c = 2147483647;
  for (let i = 0; i < 9; i += 1) {
    b = Math.floor(a);
    if (b < (a >> 27)) {
      for (let i = 0; i < 9; i += 1) {
        c = i;
      }
    } else {
      b = b;
    }
    c = Math.sign(i);
  }
  for (let i = xs.length - 1; i > 0; i -= 2) {
    b = (i ^ 2);
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      a = (Math.abs(b) >>> 26);
      c--;
      b = 2;
    }
  }
  return shown([a, b, c]);
}

function f14(xs: number[]): string {
  let a = 1e-7;
  let b = 9007199254740991;
  let c = 1e-7;
  for (let i = 8; i >= 0; i -= 1) {
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      b = 2;
    }
    a++;
    b = (c << 5);
  }
  if (b <= Math.round(b)) {
    a--;
  } else {
    b++;
  }
  return shown([a, b, c]);
}

function f15(xs: number[]): string {
  let a = 10;
  let b = 0.5;
  let c = 4294967295;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    b += i;
    b--;
    b = i;
  }
  c -= (c << 15);
  return shown([a, b, c]);
}

function f16(xs: number[]): string {
  let a = 3;
  let b = 2147483647;
  let c = 0.5;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    b++;
    for (let i = 8; i >= 0; i -= 1) {
      c++;
      if (b > b) {
        c *= b;
      } else {
        c = Math.sign((i / 2147483647));
      }
      a++;
    }
    a %= i;
  }
  b = a;
  return shown([a, b, c]);
}

function f17(xs: number[]): string {
  let a = 2147483647;
  let b = -2147483648;
  let c = 2147483647;
  for (let i = 0; i < 9; i += 1) {
    b &= (i >>> 33);
    for (let i = 0; i < xs.length; i++) {
      a = a;
      c++;
    }
    for (let i = 0; i < xs.length; i++) {
      a++;
      for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
        a %= (c & 9007199254740991);
        b++;
        b = (i + b);
      }
    }
  }
  b += (b >> 3);
  return shown([a, b, c]);
}

function f18(xs: number[]): string {
  let a = 9007199254740991;
  let b = 2147483647;
  let c = -3;
  for (let i = 0; i < xs.length; i++) {
    c++;
    b = ((i / 2147483647) + (i + i));
    a++;
  }
  a = a;
  return shown([a, b, c]);
}

function f19(xs: number[]): string {
  let a = -2147483648;
  let b = 7;
  let c = 7;
  for (let i = 0; i < xs.length; i++) {
    c %= (xs[Math.abs(i) % 5] ?? 2147483647);
    a = (xs[Math.abs(i) % 5] ?? 4294967295);
    c++;
  }
  a -= c;
  return shown([a, b, c]);
}

function f20(xs: number[]): string {
  let a = 2147483647;
  let b = 7;
  let c = -1;
  for (let i = 0; i < 4; i += 0.5) {
    for (let i = 0; i < 4; i += 0.5) {
      if (a < -2147483648) {
        c = ((i & 9007199254740991) >>> 16);
      } else {
        a++;
      }
    }
    b++;
    b &= b;
  }
  if (b >= 255) {
    if (b >= b) {
      a = Math.abs(a);
    } else {
      if (c !== a) {
        b = (c | Math.abs(255));
      } else {
        a = Math.floor(0.5);
      }
    }
  } else {
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      c = a;
      a = ((c + -3) * (xs[Math.abs(c) % 5] ?? 65536));
    }
  }
  return shown([a, b, c]);
}

function f21(xs: number[]): string {
  let a = 10;
  let b = 65536;
  let c = 1;
  for (let i = 0; i < xs.length; i++) {
    if (a > a) {
      if (b === -(c)) {
        c = ((xs[Math.abs(255) % 5] ?? 4294967295) ^ (i + i));
      } else {
        a = i;
      }
    } else {
      c = (xs[Math.abs((1 >>> 21)) % 5] ?? 65536);
    }
    if (c >= (a << 11)) {
      for (let i = xs.length - 1; i > 0; i -= 2) {
        b = ((a / 255) << 31);
        c %= i;
        c = ((xs[Math.abs(b) % 5] ?? 10) + 1e-7);
      }
    } else {
      for (let i = 0; i < 4; i += 0.5) {
        b = ((0 % a) - a);
      }
    }
    b += c;
  }
  b &= c;
  return shown([a, b, c]);
}

function f22(xs: number[]): string {
  let a = 7;
  let b = 1;
  let c = 2;
  for (let i = -4; i < 12; i += 3) {
    a += c;
    if (b < (xs[Math.abs(b) % 5] ?? 3)) {
      b |= (b + i);
    } else {
      if (b === a) {
        b = a;
      } else {
        c--;
      }
    }
    b--;
  }
  a = b;
  return shown([a, b, c]);
}

function f23(xs: number[]): string {
  let a = 0.5;
  let b = 0.5;
  let c = -3;
  for (let i = 0; i < 9; i += 1) {
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      b = (b >> 7);
      for (let i = -4; i < 12; i += 3) {
        a = 65536;
        c = 10;
      }
    }
    if (b <= a) {
      a %= (xs[Math.abs(i) % 5] ?? 3);
    } else {
      b &= a;
    }
    b--;
  }
  c = ((xs[Math.abs(-2147483648) % 5] ?? -3) & 1e-7);
  return shown([a, b, c]);
}

function f24(xs: number[]): string {
  let a = 3;
  let b = 0.5;
  let c = 2;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    a = c;
    if (b !== b) {
      c--;
    } else {
      for (let i = 0; i < xs.length; i++) {
        a = (xs[Math.abs(i) % 5] ?? 10);
        b++;
      }
    }
    b = a;
  }
  c++;
  return shown([a, b, c]);
}

function f25(xs: number[]): string {
  let a = 255;
  let b = 2;
  let c = 9007199254740991;
  for (let i = 8; i >= 0; i -= 1) {
    b--;
    c++;
    a *= 9007199254740991;
  }
  a |= (xs[Math.abs(1e-7) % 5] ?? 65536);
  return shown([a, b, c]);
}

function f26(xs: number[]): string {
  let a = 0.5;
  let b = 0;
  let c = 3;
  for (let i = 0; i < 4; i += 0.5) {
    b *= b;
    if (b === a) {
      for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
        c = (xs[Math.abs(b) % 5] ?? 9007199254740991);
        b--;
        a = a;
      }
    } else {
      for (let i = xs.length - 1; i > 0; i -= 2) {
        a--;
        a++;
        c -= b;
      }
    }
    for (let i = 8; i >= 0; i -= 1) {
      b -= i;
    }
  }
  for (let i = 0; i < 4; i += 0.5) {
    c = (b + (xs[Math.abs(b) % 5] ?? -3));
    c = (i % 0.5);
  }
  return shown([a, b, c]);
}

function f27(xs: number[]): string {
  let a = 2;
  let b = 65536;
  let c = 0.5;
  for (let i = -4; i < 12; i += 3) {
    c = -((2147483647 * a));
    b = i;
    b += Math.abs(c);
  }
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    if (a <= c) {
      for (let i = 0; i < 9; i += 1) {
        c += -3;
        c = Math.ceil((c * b));
      }
    } else {
      c = ((c >>> 7) >>> 29);
    }
    c++;
    b--;
  }
  return shown([a, b, c]);
}

function f28(xs: number[]): string {
  let a = 9007199254740991;
  let b = 9007199254740991;
  let c = 2;
  for (let i = -4; i < 12; i += 3) {
    b -= c;
    b %= a;
    b = b;
  }
  a = (c + (a + c));
  return shown([a, b, c]);
}

function f29(xs: number[]): string {
  let a = -1;
  let b = -3;
  let c = 0.5;
  for (let i = 8; i >= 0; i -= 1) {
    a = ((xs[Math.abs(c) % 5] ?? 3) >> 28);
    for (let i = 0; i < 4; i += 0.5) {
      c %= -1;
      a = ((1e-7 / i) >>> 13);
    }
    b = b;
  }
  if (b < (xs[Math.abs(c) % 5] ?? 65536)) {
    c += a;
  } else {
    a++;
  }
  return shown([a, b, c]);
}

function f30(xs: number[]): string {
  let a = 3;
  let b = 4294967295;
  let c = 255;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    a = i;
    a -= (b + a);
    c |= (a % b);
  }
  b--;
  return shown([a, b, c]);
}

function f31(xs: number[]): string {
  let a = 1;
  let b = 255;
  let c = 1;
  for (let i = 8; i >= 0; i -= 1) {
    a++;
    a = -3;
    b = Math.floor((i * 255));
  }
  a &= 9007199254740991;
  return shown([a, b, c]);
}

function f32(xs: number[]): string {
  let a = 0;
  let b = 1;
  let c = 0.5;
  for (let i = 0; i < 9; i += 1) {
    if (c === c) {
      c = i;
    } else {
      a--;
    }
    b *= (10 / 3);
    a = a;
  }
  for (let i = 8; i >= 0; i -= 1) {
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      a = -(Math.abs(b));
      c++;
      if (b !== (i - 2147483647)) {
        a = b;
      } else {
        a = (xs[Math.abs(0.5) % 5] ?? 9007199254740991);
      }
    }
    c += i;
  }
  return shown([a, b, c]);
}

function f33(xs: number[]): string {
  let a = 1;
  let b = 3;
  let c = 3;
  for (let i = 8; i >= 0; i -= 1) {
    a = ((c - -1) * 3);
    if (a < Math.ceil(-2147483648)) {
      if (b <= (2 * b)) {
        a = Math.ceil(a);
      } else {
        c *= (b % i);
      }
    } else {
      for (let i = 0; i < 9; i += 1) {
        b = c;
        b -= (b + i);
        c++;
      }
    }
    for (let i = xs.length - 1; i > 0; i -= 2) {
      for (let i = 8; i >= 0; i -= 1) {
        b = ((0.5 >> 14) + 65536);
        a = (0.5 / (xs[Math.abs(a) % 5] ?? 0.5));
        a++;
      }
    }
  }
  b--;
  return shown([a, b, c]);
}

function f34(xs: number[]): string {
  let a = 255;
  let b = -2147483648;
  let c = -3;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    if (b >= -3) {
      b = ((i - i) >> 16);
    } else {
      b = a;
    }
    for (let i = -4; i < 12; i += 3) {
      b--;
      c = b;
    }
    c = ((255 - 9007199254740991) | c);
  }
  b++;
  return shown([a, b, c]);
}

function f35(xs: number[]): string {
  let a = 65536;
  let b = -3;
  let c = 1e-7;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    a = (10 - 4294967295);
    c++;
    c = (xs[Math.abs((xs[Math.abs(a) % 5] ?? 2)) % 5] ?? 2147483647);
  }
  c = (xs[Math.abs((b | 1e-7)) % 5] ?? 255);
  return shown([a, b, c]);
}

function f36(xs: number[]): string {
  let a = 0.5;
  let b = 3;
  let c = 2147483647;
  for (let i = -4; i < 12; i += 3) {
    c |= (b / -2147483648);
    for (let i = 8; i >= 0; i -= 1) {
      if (a <= 1) {
        a = 3;
      } else {
        a = c;
      }
    }
    c = b;
  }
  for (let i = 8; i >= 0; i -= 1) {
    a = (b & (b - i));
    b++;
  }
  return shown([a, b, c]);
}

function f37(xs: number[]): string {
  let a = 0.5;
  let b = 255;
  let c = -2147483648;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    if (b < Math.ceil(i)) {
      if (c < 1e-7) {
        c %= (i - c);
      } else {
        b -= Math.floor(b);
      }
    } else {
      c = Math.trunc(a);
    }
    a |= (xs[Math.abs(a) % 5] ?? 2);
    if (c === 2) {
      c--;
    } else {
      b++;
    }
  }
  for (let i = 8; i >= 0; i -= 1) {
    b++;
    b &= i;
  }
  return shown([a, b, c]);
}

function f38(xs: number[]): string {
  let a = 65536;
  let b = 1;
  let c = 1;
  for (let i = -4; i < 12; i += 3) {
    c -= (xs[Math.abs(2) % 5] ?? 255);
    for (let i = xs.length - 1; i > 0; i -= 2) {
      for (let i = 8; i >= 0; i -= 1) {
        c = (c >> 14);
      }
      if (c === Math.ceil(a)) {
        c = (b / (c * 10));
      } else {
        a = (i >> 21);
      }
      a = Math.ceil(c);
    }
    if (a > i) {
      a--;
    } else {
      c = a;
    }
  }
  b &= (c + b);
  return shown([a, b, c]);
}

function f39(xs: number[]): string {
  let a = -3;
  let b = 3;
  let c = 3;
  for (let i = -4; i < 12; i += 3) {
    a |= (c - i);
    a = (a << 15);
    a--;
  }
  b = (xs[Math.abs(2) % 5] ?? 0.5);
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
