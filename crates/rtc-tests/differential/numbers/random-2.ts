// Written by crates/rtc-tests/examples/random_numbers.rs with the seed 2.

function shown(values: number[]): string {
  return values.map((value) => (Object.is(value, -0) ? "-0" : String(value))).join(" ");
}

function f0(xs: number[]): string {
  let a = 9007199254740991;
  let b = 2;
  let c = 1e-7;
  for (let i = 8; i >= 0; i -= 1) {
    b++;
    c++;
    c = (3 << 32);
  }
  a &= (a * b);
  return shown([a, b, c]);
}

function f1(xs: number[]): string {
  let a = 9007199254740991;
  let b = 0;
  let c = 4294967295;
  for (let i = -4; i < 12; i += 3) {
    a = ((xs[Math.abs(i) % 5] ?? 3) | (xs[Math.abs(i) % 5] ?? -1));
    c = (0 >> 29);
    a = c;
  }
  c = 4294967295;
  return shown([a, b, c]);
}

function f2(xs: number[]): string {
  let a = 1;
  let b = 9007199254740991;
  let c = 2147483647;
  for (let i = 8; i >= 0; i -= 1) {
    c--;
    if (b < Math.round(i)) {
      b = (-1 / (xs[Math.abs(i) % 5] ?? 4294967295));
    } else {
      c = 1e-7;
    }
    b &= b;
  }
  for (let i = xs.length - 1; i > 0; i -= 2) {
    if (b <= (i >> 2)) {
      a = (c & a);
    } else {
      c = i;
    }
  }
  return shown([a, b, c]);
}

function f3(xs: number[]): string {
  let a = 0.5;
  let b = 3;
  let c = -1;
  for (let i = 0; i < 4; i += 0.5) {
    if (a >= (xs[Math.abs(c) % 5] ?? 7)) {
      if (a >= (c << 19)) {
        b *= c;
      } else {
        a = i;
      }
    } else {
      c += i;
    }
    for (let i = 0; i < xs.length; i++) {
      c = (i & (xs[Math.abs(c) % 5] ?? 255));
    }
    if (c < (a + 2)) {
      a = c;
    } else {
      for (let i = xs.length - 1; i > 0; i -= 2) {
        b = 7;
        c = (i + (c - 7));
      }
    }
  }
  c = ((a - a) << 25);
  return shown([a, b, c]);
}

function f4(xs: number[]): string {
  let a = 10;
  let b = 255;
  let c = -3;
  for (let i = 0; i < 4; i += 0.5) {
    a--;
    for (let i = -4; i < 12; i += 3) {
      b = i;
      if (b < Math.floor(a)) {
        c++;
      } else {
        b--;
      }
      b += (c << 25);
    }
    b = (b / Math.round(a));
  }
  b--;
  return shown([a, b, c]);
}

function f5(xs: number[]): string {
  let a = 2147483647;
  let b = 1;
  let c = 65536;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    b = a;
    a++;
    c |= b;
  }
  if (b !== (b - 65536)) {
    if (a !== -(b)) {
      b -= a;
    } else {
      b -= 7;
    }
  } else {
    b--;
  }
  return shown([a, b, c]);
}

function f6(xs: number[]): string {
  let a = 10;
  let b = 7;
  let c = 9007199254740991;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    b = (Math.abs(b) + (xs[Math.abs(2147483647) % 5] ?? 3));
    a = Math.trunc((i / a));
    b++;
  }
  b *= b;
  return shown([a, b, c]);
}

function f7(xs: number[]): string {
  let a = 255;
  let b = 4294967295;
  let c = -2147483648;
  for (let i = 8; i >= 0; i -= 1) {
    b = ((a + a) | i);
    a--;
    b &= Math.floor(c);
  }
  c %= a;
  return shown([a, b, c]);
}

function f8(xs: number[]): string {
  let a = 4294967295;
  let b = 0;
  let c = 7;
  for (let i = 0; i < 9; i += 1) {
    b = c;
    for (let i = xs.length - 1; i > 0; i -= 2) {
      if (a !== (i - c)) {
        c = i;
      } else {
        a--;
      }
      for (let i = 0; i < xs.length; i++) {
        b--;
      }
      if (c === (xs[Math.abs(b) % 5] ?? 4294967295)) {
        c = (i & (a << 12));
      } else {
        b &= (c >> 28);
      }
    }
    a = ((c >> 8) & (9007199254740991 + 65536));
  }
  a = ((b * b) + (c * b));
  return shown([a, b, c]);
}

function f9(xs: number[]): string {
  let a = -2147483648;
  let b = 3;
  let c = -2147483648;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    c = 2;
    a = a;
    for (let i = 0; i < xs.length; i++) {
      c = ((xs[Math.abs(7) % 5] ?? 3) - (c + i));
      c++;
      b = a;
    }
  }
  c = c;
  return shown([a, b, c]);
}

function f10(xs: number[]): string {
  let a = 7;
  let b = 0.5;
  let c = 9007199254740991;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    for (let i = 0; i < xs.length; i++) {
      a |= a;
      if (a >= (a * 65536)) {
        a = (xs[Math.abs(b) % 5] ?? 2);
      } else {
        c += a;
      }
      c--;
    }
    for (let i = -4; i < 12; i += 3) {
      c = (i % (i - b));
    }
    b--;
  }
  b = c;
  return shown([a, b, c]);
}

function f11(xs: number[]): string {
  let a = -2147483648;
  let b = -1;
  let c = 0;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    a = (c >>> 12);
    b -= (a / 0);
    b = Math.abs((c >>> 5));
  }
  if (b !== (65536 & -1)) {
    c--;
  } else {
    for (let i = xs.length - 1; i > 0; i -= 2) {
      for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
        c = c;
        b++;
      }
      c -= 9007199254740991;
    }
  }
  return shown([a, b, c]);
}

function f12(xs: number[]): string {
  let a = 0.5;
  let b = 255;
  let c = 255;
  for (let i = -4; i < 12; i += 3) {
    if (b !== (a % b)) {
      b++;
    } else {
      for (let i = -4; i < 12; i += 3) {
        b--;
      }
    }
    for (let i = -4; i < 12; i += 3) {
      a = (255 * a);
      c = 1;
    }
    a = i;
  }
  b--;
  return shown([a, b, c]);
}

function f13(xs: number[]): string {
  let a = 2;
  let b = 1;
  let c = 0;
  for (let i = 0; i < 4; i += 0.5) {
    for (let i = 0; i < 9; i += 1) {
      c = c;
      c += Math.floor(2147483647);
    }
    a += (65536 + a);
    a = 0;
  }
  a = (xs[Math.abs(b) % 5] ?? 1e-7);
  return shown([a, b, c]);
}

function f14(xs: number[]): string {
  let a = 1;
  let b = 0;
  let c = 9007199254740991;
  for (let i = 0; i < 9; i += 1) {
    a++;
    if (c !== (c << 13)) {
      a = b;
    } else {
      for (let i = 8; i >= 0; i -= 1) {
        c = 9007199254740991;
      }
    }
    if (b >= (xs[Math.abs(0) % 5] ?? 2147483647)) {
      for (let i = 0; i < 9; i += 1) {
        b = Math.sign(b);
      }
    } else {
      a = a;
    }
  }
  if (c === a) {
    c %= 7;
  } else {
    c = (b >>> 18);
  }
  return shown([a, b, c]);
}

function f15(xs: number[]): string {
  let a = 4294967295;
  let b = 65536;
  let c = 9007199254740991;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    c = (xs[Math.abs(b) % 5] ?? -1);
    c++;
    b = (c ^ (xs[Math.abs(a) % 5] ?? 4294967295));
  }
  b -= (3 >> 13);
  return shown([a, b, c]);
}

function f16(xs: number[]): string {
  let a = 10;
  let b = 3;
  let c = 7;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    for (let i = 0; i < 9; i += 1) {
      a = (xs[Math.abs((-2147483648 * c)) % 5] ?? 9007199254740991);
      b |= (i % a);
      a = a;
    }
    b = 1e-7;
    a++;
  }
  for (let i = 8; i >= 0; i -= 1) {
    b %= (i >> 10);
  }
  return shown([a, b, c]);
}

function f17(xs: number[]): string {
  let a = 4294967295;
  let b = 2147483647;
  let c = 255;
  for (let i = 0; i < 4; i += 0.5) {
    b &= i;
    b = (xs[Math.abs(c) % 5] ?? -2147483648);
    c *= c;
  }
  c++;
  return shown([a, b, c]);
}

function f18(xs: number[]): string {
  let a = -1;
  let b = 1;
  let c = 1e-7;
  for (let i = 0; i < 9; i += 1) {
    b--;
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      c += (i >> 17);
      for (let i = xs.length - 1; i > 0; i -= 2) {
        b = Math.round((i + i));
      }
    }
    if (b < Math.floor(-2147483648)) {
      b = ((a & a) / (3 / 10));
    } else {
      c--;
    }
  }
  if (a < b) {
    a = Math.ceil(a);
  } else {
    a *= (xs[Math.abs(c) % 5] ?? 65536);
  }
  return shown([a, b, c]);
}

function f19(xs: number[]): string {
  let a = 3;
  let b = 255;
  let c = -2147483648;
  for (let i = 8; i >= 0; i -= 1) {
    a = c;
    c = c;
    if (b <= 0.5) {
      b = (b * a);
    } else {
      b -= b;
    }
  }
  for (let i = -4; i < 12; i += 3) {
    b = 3;
    a = (Math.ceil(i) | (a & i));
  }
  return shown([a, b, c]);
}

function f20(xs: number[]): string {
  let a = 0.5;
  let b = -1;
  let c = 10;
  for (let i = -4; i < 12; i += 3) {
    for (let i = 8; i >= 0; i -= 1) {
      if (c <= (b + b)) {
        a = ((65536 >> 8) * c);
      } else {
        a += b;
      }
      if (a <= Math.floor(i)) {
        c &= c;
      } else {
        b = (xs[Math.abs((1 % 7)) % 5] ?? 255);
      }
      c -= (c << 23);
    }
    for (let i = 0; i < 9; i += 1) {
      c = ((xs[Math.abs(i) % 5] ?? -2147483648) >>> 29);
    }
    a = Math.sign(i);
  }
  b--;
  return shown([a, b, c]);
}

function f21(xs: number[]): string {
  let a = 7;
  let b = 10;
  let c = 1;
  for (let i = -4; i < 12; i += 3) {
    if (c <= (c << 23)) {
      if (b <= (10 ^ c)) {
        b = c;
      } else {
        a = (xs[Math.abs((2 / 65536)) % 5] ?? 65536);
      }
    } else {
      b += a;
    }
    c = Math.round(c);
    c |= i;
  }
  if (c > 2147483647) {
    c = (xs[Math.abs(a) % 5] ?? 7);
  } else {
    for (let i = 8; i >= 0; i -= 1) {
      a = 0;
      c -= (3 + b);
      b++;
    }
  }
  return shown([a, b, c]);
}

function f22(xs: number[]): string {
  let a = 3;
  let b = 1;
  let c = 0;
  for (let i = 0; i < 4; i += 0.5) {
    if (b === (i << 22)) {
      c %= (i & c);
    } else {
      c |= (xs[Math.abs(1) % 5] ?? 9007199254740991);
    }
    b |= Math.abs(b);
    a = ((xs[Math.abs(i) % 5] ?? 3) << 24);
  }
  for (let i = 0; i < xs.length; i++) {
    c = (xs[Math.abs((0 & i)) % 5] ?? 0.5);
    for (let i = xs.length - 1; i > 0; i -= 2) {
      b = ((a % a) + i);
      c = b;
    }
  }
  return shown([a, b, c]);
}

function f23(xs: number[]): string {
  let a = 1e-7;
  let b = 0.5;
  let c = -1;
  for (let i = 8; i >= 0; i -= 1) {
    if (b > (i & 255)) {
      a = i;
    } else {
      for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
        c = b;
        b = b;
        a %= (i / b);
      }
    }
    a++;
    if (b > 10) {
      if (c >= (c << 21)) {
        a = (xs[Math.abs((i << 30)) % 5] ?? 2147483647);
      } else {
        c &= i;
      }
    } else {
      b = Math.trunc((xs[Math.abs(b) % 5] ?? -2147483648));
    }
  }
  c = a;
  return shown([a, b, c]);
}

function f24(xs: number[]): string {
  let a = -2147483648;
  let b = 65536;
  let c = 2147483647;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    if (a < (4294967295 | c)) {
      a++;
    } else {
      c = a;
    }
    for (let i = 0; i < xs.length; i++) {
      for (let i = 8; i >= 0; i -= 1) {
        c = i;
      }
      for (let i = -4; i < 12; i += 3) {
        a = Math.round((xs[Math.abs(i) % 5] ?? 2));
      }
    }
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      c = (Math.ceil(i) >> 28);
    }
  }
  if (c >= a) {
    if (b === Math.ceil(c)) {
      for (let i = 0; i < 4; i += 0.5) {
        a = ((xs[Math.abs(i) % 5] ?? 0) - (xs[Math.abs(b) % 5] ?? 0.5));
        b = (255 >>> 29);
      }
    } else {
      if (c <= (c << 7)) {
        c++;
      } else {
        b = a;
      }
    }
  } else {
    if (c > (c >>> 14)) {
      b = a;
    } else {
      c++;
    }
  }
  return shown([a, b, c]);
}

function f25(xs: number[]): string {
  let a = 0;
  let b = 10;
  let c = 2;
  for (let i = 8; i >= 0; i -= 1) {
    b--;
    a &= Math.round(2);
    a = a;
  }
  a++;
  return shown([a, b, c]);
}

function f26(xs: number[]): string {
  let a = 7;
  let b = -3;
  let c = 7;
  for (let i = 0; i < xs.length; i++) {
    for (let i = 0; i < 4; i += 0.5) {
      b++;
    }
    if (a < c) {
      for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
        b = (xs[Math.abs((b * a)) % 5] ?? 9007199254740991);
        b--;
        a = b;
      }
    } else {
      a--;
    }
    b = (Math.floor(i) >> 31);
  }
  c--;
  return shown([a, b, c]);
}

function f27(xs: number[]): string {
  let a = 255;
  let b = 255;
  let c = 1e-7;
  for (let i = 0; i < xs.length; i++) {
    c = ((c - i) << 31);
    a++;
    b -= b;
  }
  b = a;
  return shown([a, b, c]);
}

function f28(xs: number[]): string {
  let a = 2;
  let b = 2;
  let c = 1;
  for (let i = 0; i < 4; i += 0.5) {
    a--;
    if (b > (i >>> 9)) {
      if (a >= -3) {
        b = i;
      } else {
        b |= 1e-7;
      }
    } else {
      b = ((xs[Math.abs(b) % 5] ?? 2147483647) ^ (xs[Math.abs(a) % 5] ?? 0));
    }
    a = (10 + (1e-7 + b));
  }
  for (let i = 8; i >= 0; i -= 1) {
    a = b;
    if (a > Math.trunc(i)) {
      for (let i = 0; i < 9; i += 1) {
        b--;
        a |= c;
      }
    } else {
      c = (xs[Math.abs(9007199254740991) % 5] ?? -3);
    }
    a = Math.ceil(c);
  }
  return shown([a, b, c]);
}

function f29(xs: number[]): string {
  let a = 9007199254740991;
  let b = 65536;
  let c = -3;
  for (let i = 0; i < 4; i += 0.5) {
    for (let i = xs.length - 1; i > 0; i -= 2) {
      b &= Math.trunc(a);
    }
    c--;
    for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
      if (c <= (i + i)) {
        c &= (255 + c);
      } else {
        b = (xs[Math.abs((b >>> 12)) % 5] ?? -1);
      }
    }
  }
  a = ((b + 1) >> 24);
  return shown([a, b, c]);
}

function f30(xs: number[]): string {
  let a = 4294967295;
  let b = 65536;
  let c = 0.5;
  for (let i = 0; i < xs.length; i++) {
    if (c > i) {
      a--;
    } else {
      a = 0;
    }
    c++;
    for (let i = 0; i < xs.length; i++) {
      a -= a;
    }
  }
  c -= (b / a);
  return shown([a, b, c]);
}

function f31(xs: number[]): string {
  let a = 3;
  let b = 9007199254740991;
  let c = 4294967295;
  for (let i = -4; i < 12; i += 3) {
    b = Math.sign((i + i));
    a = 0.5;
    for (let i = 0; i < 9; i += 1) {
      c = 0.5;
    }
  }
  b %= (xs[Math.abs(0) % 5] ?? 10);
  return shown([a, b, c]);
}

function f32(xs: number[]): string {
  let a = 0.5;
  let b = 255;
  let c = 255;
  for (let i = 8; i >= 0; i -= 1) {
    c = i;
    b &= Math.sign(9007199254740991);
    if (c > (10 - a)) {
      b = (-3 >>> 26);
    } else {
      b &= i;
    }
  }
  c--;
  return shown([a, b, c]);
}

function f33(xs: number[]): string {
  let a = -2147483648;
  let b = 0.5;
  let c = 7;
  for (let i = -4; i < 12; i += 3) {
    a = i;
    a |= Math.sign(1);
    b++;
  }
  a--;
  return shown([a, b, c]);
}

function f34(xs: number[]): string {
  let a = 2147483647;
  let b = 0;
  let c = 3;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    b -= 2147483647;
    b = ((b % a) << 20);
    if (b < (a + b)) {
      b--;
    } else {
      b++;
    }
  }
  c &= 7;
  return shown([a, b, c]);
}

function f35(xs: number[]): string {
  let a = 0;
  let b = -3;
  let c = -3;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    b -= (255 - i);
    a = ((b - 1e-7) << 23);
    c %= i;
  }
  b = a;
  return shown([a, b, c]);
}

function f36(xs: number[]): string {
  let a = 3;
  let b = 0.5;
  let c = -1;
  for (let i = 0; i < 4; i += 0.5) {
    for (let i = xs.length - 1; i > 0; i -= 2) {
      c = (b << 20);
    }
    if (a > (b * b)) {
      b = ((i - 3) + b);
    } else {
      for (let i = 0; i < 4; i += 0.5) {
        a--;
        a -= (7 ^ c);
        b = b;
      }
    }
    for (let i = 8; i >= 0; i -= 1) {
      b = (xs[Math.abs(2147483647) % 5] ?? 0.5);
      c = ((i - 9007199254740991) + c);
      c = (b << 3);
    }
  }
  c++;
  return shown([a, b, c]);
}

function f37(xs: number[]): string {
  let a = 7;
  let b = 2147483647;
  let c = 2;
  for (let i = 0; i < xs.length; i++) {
    for (let i = 0; i < 4; i += 0.5) {
      a += b;
      if (a === 1) {
        a--;
      } else {
        b = (xs[Math.abs((xs[Math.abs(-1) % 5] ?? 0.5)) % 5] ?? -3);
      }
    }
    b = c;
    if (c < (-2147483648 << 3)) {
      a = c;
    } else {
      a = 1;
    }
  }
  c++;
  return shown([a, b, c]);
}

function f38(xs: number[]): string {
  let a = -1;
  let b = 2147483647;
  let c = 7;
  for (let i = 0; i < 9; i += 1) {
    a--;
    a = Math.trunc(i);
    if (b < b) {
      b = 0;
    } else {
      c = a;
    }
  }
  a = (xs[Math.abs(2147483647) % 5] ?? 10);
  return shown([a, b, c]);
}

function f39(xs: number[]): string {
  let a = 0.5;
  let b = 2147483647;
  let c = 2;
  for (let i = -4; i < 12; i += 3) {
    a += (-2147483648 >> 5);
    c++;
    if (a !== 0) {
      b--;
    } else {
      a = i;
    }
  }
  if (b <= c) {
    b = b;
  } else {
    if (a === b) {
      c %= Math.trunc(b);
    } else {
      for (let i = -4; i < 12; i += 3) {
        c = i;
        a++;
      }
    }
  }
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
