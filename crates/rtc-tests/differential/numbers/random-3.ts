// Written by crates/rtc-tests/examples/random_numbers.rs with the seed 3.

function shown(values: number[]): string {
  return values.map((value) => (Object.is(value, -0) ? "-0" : String(value))).join(" ");
}

function f0(xs: number[]): string {
  let a = 4294967295;
  let b = 255;
  let c = 1;
  for (let i = 0; i < 9; i += 1) {
    a = b;
    c = 1e-7;
    b = Math.sign((i * 4294967295));
  }
  a--;
  return shown([a, b, c]);
}

function f1(xs: number[]): string {
  let a = 7;
  let b = 10;
  let c = 7;
  for (let i = 0; i < 4; i += 0.5) {
    b %= 10;
    c = ((7 + 3) - 0);
    b = -((a << 23));
  }
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    if (b === (c ^ c)) {
      for (let i = 0; i < 9; i += 1) {
        c = b;
      }
    } else {
      b = 0.5;
    }
  }
  return shown([a, b, c]);
}

function f2(xs: number[]): string {
  let a = 0.5;
  let b = 4294967295;
  let c = 0.5;
  for (let i = 0; i < xs.length; i++) {
    if (c <= Math.trunc(c)) {
      b = 1;
    } else {
      c++;
    }
    for (let i = 0; i < 9; i += 1) {
      a = -2147483648;
      a |= Math.abs(a);
      for (let i = xs.length - 1; i > 0; i -= 2) {
        a -= c;
      }
    }
    c = (xs[Math.abs(a) % 5] ?? -2147483648);
  }
  a++;
  return shown([a, b, c]);
}

function f3(xs: number[]): string {
  let a = 255;
  let b = 0.5;
  let c = 9007199254740991;
  for (let i = 0; i < 9; i += 1) {
    b |= i;
    if (b < -(0)) {
      if (b <= (b + 4294967295)) {
        c |= i;
      } else {
        a = Math.round(b);
      }
    } else {
      a = Math.ceil(c);
    }
    c++;
  }
  c = c;
  return shown([a, b, c]);
}

function f4(xs: number[]): string {
  let a = 1;
  let b = 3;
  let c = 65536;
  for (let i = -4; i < 12; i += 3) {
    b -= (1e-7 - 2);
    a = ((0.5 * 2) ^ (c | 255));
    c = 9007199254740991;
  }
  c = c;
  return shown([a, b, c]);
}

function f5(xs: number[]): string {
  let a = 3;
  let b = 2;
  let c = -2147483648;
  for (let i = 0; i < 4; i += 0.5) {
    for (let i = 0; i < 9; i += 1) {
      b = (b * c);
      a--;
    }
    c = c;
    c++;
  }
  a += (0 % c);
  return shown([a, b, c]);
}

function f6(xs: number[]): string {
  let a = 2147483647;
  let b = 9007199254740991;
  let c = -3;
  for (let i = -4; i < 12; i += 3) {
    for (let i = xs.length - 1; i > 0; i -= 2) {
      if (b === a) {
        b = c;
      } else {
        c *= (b >> 9);
      }
      a &= a;
    }
    a++;
    if (c > Math.round(i)) {
      if (b >= (i - i)) {
        a = c;
      } else {
        b = b;
      }
    } else {
      if (c <= (a | b)) {
        c--;
      } else {
        a %= b;
      }
    }
  }
  for (let i = 0; i < xs.length; i++) {
    a = Math.trunc(Math.sign(4294967295));
    for (let i = 8; i >= 0; i -= 1) {
      for (let i = -4; i < 12; i += 3) {
        c++;
        a |= i;
        b = -((b - 3));
      }
      b = a;
      a = (Math.round(a) << 16);
    }
    c *= (a / a);
  }
  return shown([a, b, c]);
}

function f7(xs: number[]): string {
  let a = -1;
  let b = 1;
  let c = -3;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    if (c >= (b * b)) {
      a = ((b >>> 2) * 10);
    } else {
      b = (65536 - a);
    }
    c = c;
    for (let i = 0; i < xs.length; i++) {
      if (a < (c >>> 15)) {
        b = c;
      } else {
        a--;
      }
      c -= i;
    }
  }
  b %= (xs[Math.abs(c) % 5] ?? 0);
  return shown([a, b, c]);
}

function f8(xs: number[]): string {
  let a = -3;
  let b = 7;
  let c = 4294967295;
  for (let i = 0; i < 9; i += 1) {
    c--;
    if (a <= Math.round(1e-7)) {
      a = a;
    } else {
      a *= i;
    }
    c = (i + i);
  }
  a--;
  return shown([a, b, c]);
}

function f9(xs: number[]): string {
  let a = 0.5;
  let b = -2147483648;
  let c = 10;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    b = (Math.floor(-2147483648) >> 15);
    a = i;
    a = 9007199254740991;
  }
  for (let i = 0; i < 4; i += 0.5) {
    a = Math.round((a << 32));
    c = -3;
  }
  return shown([a, b, c]);
}

function f10(xs: number[]): string {
  let a = 2;
  let b = 2147483647;
  let c = 65536;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    if (a === i) {
      a -= b;
    } else {
      c = 3;
    }
    if (b > Math.sign(10)) {
      a = i;
    } else {
      c--;
    }
    b = c;
  }
  a--;
  return shown([a, b, c]);
}

function f11(xs: number[]): string {
  let a = 7;
  let b = 65536;
  let c = 1;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    for (let i = -4; i < 12; i += 3) {
      for (let i = -4; i < 12; i += 3) {
        b |= 255;
        b++;
      }
      a += b;
      b += i;
    }
    c += a;
    a++;
  }
  a = c;
  return shown([a, b, c]);
}

function f12(xs: number[]): string {
  let a = 2;
  let b = 255;
  let c = 0;
  for (let i = 8; i >= 0; i -= 1) {
    b -= (xs[Math.abs(1e-7) % 5] ?? 0);
    if (b !== c) {
      for (let i = 8; i >= 0; i -= 1) {
        c++;
        c = ((i ^ i) ^ c);
      }
    } else {
      if (c === Math.floor(b)) {
        b--;
      } else {
        c = ((b - c) + (a / 9007199254740991));
      }
    }
    for (let i = 8; i >= 0; i -= 1) {
      a %= (2147483647 + 0.5);
    }
  }
  c--;
  return shown([a, b, c]);
}

function f13(xs: number[]): string {
  let a = 2147483647;
  let b = 0.5;
  let c = 9007199254740991;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    b--;
    a &= b;
    c--;
  }
  if (c > Math.ceil(b)) {
    c++;
  } else {
    if (c > (b + 2147483647)) {
      b = (Math.round(7) >> 26);
    } else {
      b = ((a ^ -3) - (2147483647 % 0.5));
    }
  }
  return shown([a, b, c]);
}

function f14(xs: number[]): string {
  let a = -3;
  let b = 2147483647;
  let c = -1;
  for (let i = 0; i < 4; i += 0.5) {
    c |= (i * -1);
    for (let i = 0; i < 4; i += 0.5) {
      for (let i = xs.length - 1; i > 0; i -= 2) {
        a %= b;
        b--;
        a--;
      }
    }
    if (b > i) {
      if (b < Math.abs(a)) {
        c = (c + Math.sign(b));
      } else {
        a++;
      }
    } else {
      if (a <= a) {
        c = 2;
      } else {
        b--;
      }
    }
  }
  if (a > (xs[Math.abs(a) % 5] ?? -2147483648)) {
    b = ((10 & a) + (b ^ a));
  } else {
    a++;
  }
  return shown([a, b, c]);
}

function f15(xs: number[]): string {
  let a = 0;
  let b = -3;
  let c = 0;
  for (let i = 0; i < 9; i += 1) {
    c = ((a + b) + a);
    a = ((c & b) >>> 1);
    b = b;
  }
  c = Math.ceil((-3 / c));
  return shown([a, b, c]);
}

function f16(xs: number[]): string {
  let a = 1e-7;
  let b = 1;
  let c = -2147483648;
  for (let i = 0; i < 4; i += 0.5) {
    a = ((xs[Math.abs(b) % 5] ?? 65536) >>> 31);
    b = c;
    if (b <= 1) {
      if (a !== (b / c)) {
        c = -(i);
      } else {
        c = ((-3 << 17) / c);
      }
    } else {
      for (let i = -4; i < 12; i += 3) {
        a = ((b + b) << 6);
      }
    }
  }
  c |= Math.ceil(4294967295);
  return shown([a, b, c]);
}

function f17(xs: number[]): string {
  let a = 255;
  let b = 65536;
  let c = -1;
  for (let i = 0; i < xs.length; i++) {
    b *= (xs[Math.abs(a) % 5] ?? 0.5);
    c = c;
    a = 9007199254740991;
  }
  c--;
  return shown([a, b, c]);
}

function f18(xs: number[]): string {
  let a = 1;
  let b = 2;
  let c = 0.5;
  for (let i = -4; i < 12; i += 3) {
    b--;
    c = 0.5;
    if (c <= (xs[Math.abs(a) % 5] ?? 2)) {
      c &= 1;
    } else {
      c %= b;
    }
  }
  if (c === (0 >> 1)) {
    a = Math.abs(0.5);
  } else {
    for (let i = 0; i < xs.length; i++) {
      c = Math.sign((i << 28));
      b &= (a * -2147483648);
    }
  }
  return shown([a, b, c]);
}

function f19(xs: number[]): string {
  let a = -3;
  let b = 9007199254740991;
  let c = 0;
  for (let i = 8; i >= 0; i -= 1) {
    c &= b;
    b |= (-3 + i);
    c = 9007199254740991;
  }
  a *= 2147483647;
  return shown([a, b, c]);
}

function f20(xs: number[]): string {
  let a = 10;
  let b = -1;
  let c = 0;
  for (let i = -4; i < 12; i += 3) {
    a |= i;
    c--;
    b++;
  }
  a = a;
  return shown([a, b, c]);
}

function f21(xs: number[]): string {
  let a = 3;
  let b = 1e-7;
  let c = -3;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    a = (xs[Math.abs(Math.floor(c)) % 5] ?? 10);
    if (a > -1) {
      a = ((b * -2147483648) - 0.5);
    } else {
      if (a >= -3) {
        c--;
      } else {
        c++;
      }
    }
    a -= c;
  }
  b *= c;
  return shown([a, b, c]);
}

function f22(xs: number[]): string {
  let a = 255;
  let b = 7;
  let c = 0.5;
  for (let i = 0; i < 4; i += 0.5) {
    c = a;
    for (let i = xs.length - 1; i > 0; i -= 2) {
      c--;
    }
    for (let i = -4; i < 12; i += 3) {
      if (b < (b / i)) {
        c *= Math.trunc(a);
      } else {
        b = b;
      }
      if (c < c) {
        b++;
      } else {
        a |= i;
      }
      b--;
    }
  }
  a--;
  return shown([a, b, c]);
}

function f23(xs: number[]): string {
  let a = -3;
  let b = 3;
  let c = -2147483648;
  for (let i = 8; i >= 0; i -= 1) {
    a = ((i - 0.5) >> 22);
    a = Math.sign((b % c));
    for (let i = 0; i < 4; i += 0.5) {
      b += (c >> 31);
      if (a !== (xs[Math.abs(b) % 5] ?? -2147483648)) {
        b = a;
      } else {
        c %= Math.floor(i);
      }
      c++;
    }
  }
  b = -2147483648;
  return shown([a, b, c]);
}

function f24(xs: number[]): string {
  let a = -3;
  let b = 3;
  let c = 1e-7;
  for (let i = 0; i < xs.length; i++) {
    b |= Math.trunc(c);
    a |= (255 + i);
    c += (i << 6);
  }
  a--;
  return shown([a, b, c]);
}

function f25(xs: number[]): string {
  let a = 7;
  let b = -3;
  let c = 1e-7;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    a--;
    a *= (-1 << 25);
    c--;
  }
  for (let i = 0; i < 4; i += 0.5) {
    for (let i = 0; i < xs.length; i++) {
      b = -1;
      for (let i = 0; i < xs.length; i++) {
        c = (i >> 12);
        b = ((255 * b) >>> 27);
      }
    }
    for (let i = 0; i < 9; i += 1) {
      for (let i = 8; i >= 0; i -= 1) {
        b--;
      }
    }
    for (let i = -4; i < 12; i += 3) {
      b += 2;
      b--;
    }
  }
  return shown([a, b, c]);
}

function f26(xs: number[]): string {
  let a = -2147483648;
  let b = 9007199254740991;
  let c = -3;
  for (let i = 0; i < 4; i += 0.5) {
    if (c > b) {
      for (let i = -4; i < 12; i += 3) {
        a--;
        c &= b;
        b += i;
      }
    } else {
      if (b <= i) {
        a *= 2;
      } else {
        b = i;
      }
    }
    b |= b;
    if (b <= (b + b)) {
      if (a >= b) {
        b = b;
      } else {
        c++;
      }
    } else {
      if (b >= a) {
        b |= a;
      } else {
        a--;
      }
    }
  }
  a = (xs[Math.abs(b) % 5] ?? 1e-7);
  return shown([a, b, c]);
}

function f27(xs: number[]): string {
  let a = 2147483647;
  let b = 65536;
  let c = 10;
  for (let i = 8; i >= 0; i -= 1) {
    b = (c >> 6);
    a |= (2147483647 & c);
    c = i;
  }
  c = (65536 * (a >>> 23));
  return shown([a, b, c]);
}

function f28(xs: number[]): string {
  let a = 2147483647;
  let b = -2147483648;
  let c = 1;
  for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
    for (let i = 0; i < 9; i += 1) {
      a--;
      b--;
      b %= (c & 2147483647);
    }
    if (c !== 255) {
      c = a;
    } else {
      if (a < (i | i)) {
        a++;
      } else {
        b++;
      }
    }
    if (c > 0.5) {
      c = ((i % i) << 0);
    } else {
      for (let i = 0; i < 4; i += 0.5) {
        c = (-2147483648 * b);
      }
    }
  }
  b--;
  return shown([a, b, c]);
}

function f29(xs: number[]): string {
  let a = 10;
  let b = -1;
  let c = 1;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    a = ((xs[Math.abs(i) % 5] ?? 255) >> 4);
    c++;
    if (c <= i) {
      b = c;
    } else {
      b = a;
    }
  }
  if (a >= c) {
    c--;
  } else {
    a *= Math.trunc(c);
  }
  return shown([a, b, c]);
}

function f30(xs: number[]): string {
  let a = 2;
  let b = 2;
  let c = 0;
  for (let i = 8; i >= 0; i -= 1) {
    b = 4294967295;
    if (b === (c * 9007199254740991)) {
      for (let i = 0; i < xs.length; i++) {
        b = Math.ceil(i);
        a++;
        c = (xs[Math.abs((xs[Math.abs(65536) % 5] ?? 0)) % 5] ?? 3);
      }
    } else {
      a *= 7;
    }
    c = (xs[Math.abs(-(c)) % 5] ?? 7);
  }
  c = (-3 * b);
  return shown([a, b, c]);
}

function f31(xs: number[]): string {
  let a = 0.5;
  let b = 255;
  let c = 65536;
  for (let i = 8; i >= 0; i -= 1) {
    c &= (b + i);
    c = ((xs[Math.abs(i) % 5] ?? 1) >>> 26);
    for (let i = xs.length - 1; i > 0; i -= 2) {
      b--;
      c *= (c >>> 1);
    }
  }
  a *= c;
  return shown([a, b, c]);
}

function f32(xs: number[]): string {
  let a = 255;
  let b = 0.5;
  let c = 2147483647;
  for (let i = 0; i < 9; i += 1) {
    c = ((i + i) << 8);
    c--;
    c = ((xs[Math.abs(i) % 5] ?? -1) + a);
  }
  if (a > 255) {
    if (b === c) {
      c = 65536;
    } else {
      b = c;
    }
  } else {
    b = Math.sign(a);
  }
  return shown([a, b, c]);
}

function f33(xs: number[]): string {
  let a = 0.5;
  let b = 1e-7;
  let c = 0.5;
  for (let i = -4; i < 12; i += 3) {
    c = ((c * -1) + (i + c));
    if (a === (c + a)) {
      c &= (a >>> 4);
    } else {
      if (a > -(i)) {
        a--;
      } else {
        c = 7;
      }
    }
    b = c;
  }
  for (let i = 0; i < 9; i += 1) {
    b = i;
    b = i;
  }
  return shown([a, b, c]);
}

function f34(xs: number[]): string {
  let a = 10;
  let b = 255;
  let c = 1e-7;
  for (let i = 0; i < 4; i += 0.5) {
    c = 2;
    a = (Math.round(b) | (1e-7 + 2147483647));
    for (let i = xs.length - 1; i > 0; i -= 2) {
      c++;
    }
  }
  b = (xs[Math.abs(b) % 5] ?? 7);
  return shown([a, b, c]);
}

function f35(xs: number[]): string {
  let a = 1e-7;
  let b = 1e-7;
  let c = -3;
  for (let i = 0; i < 9; i += 1) {
    c += Math.ceil(4294967295);
    for (let i = 0; i < xs.length; i++) {
      b--;
      for (let i = 9007199254740986; i < 9007199254740991; i += 1) {
        b = (xs[Math.abs(b) % 5] ?? 9007199254740991);
      }
      a = b;
    }
    if (b > (xs[Math.abs(i) % 5] ?? 7)) {
      a++;
    } else {
      if (c === (xs[Math.abs(3) % 5] ?? 255)) {
        a += (c & b);
      } else {
        b = i;
      }
    }
  }
  a--;
  return shown([a, b, c]);
}

function f36(xs: number[]): string {
  let a = 9007199254740991;
  let b = 2147483647;
  let c = -3;
  for (let i = xs.length - 1; i > 0; i -= 2) {
    b--;
    a = 7;
    a &= i;
  }
  c++;
  return shown([a, b, c]);
}

function f37(xs: number[]): string {
  let a = 65536;
  let b = -1;
  let c = 2147483647;
  for (let i = -4; i < 12; i += 3) {
    a++;
    b |= i;
    for (let i = 0; i < 4; i += 0.5) {
      c = (xs[Math.abs((a + i)) % 5] ?? -1);
      c *= (c * c);
      if (c <= (-3 / i)) {
        a %= b;
      } else {
        c -= Math.abs(4294967295);
      }
    }
  }
  for (let i = -4; i < 12; i += 3) {
    b = i;
    if (a === c) {
      c++;
    } else {
      a &= a;
    }
  }
  return shown([a, b, c]);
}

function f38(xs: number[]): string {
  let a = 9007199254740991;
  let b = -3;
  let c = 65536;
  for (let i = 8; i >= 0; i -= 1) {
    c = ((xs[Math.abs(b) % 5] ?? 2147483647) << 5);
    for (let i = 8; i >= 0; i -= 1) {
      b = a;
      for (let i = 0; i < xs.length; i++) {
        b = (xs[Math.abs(2) % 5] ?? 255);
      }
      a--;
    }
    b = b;
  }
  c = Math.round(c);
  return shown([a, b, c]);
}

function f39(xs: number[]): string {
  let a = 2147483647;
  let b = 9007199254740991;
  let c = 10;
  for (let i = 0; i < 9; i += 1) {
    if (a > (xs[Math.abs(i) % 5] ?? 4294967295)) {
      c = ((b + 4294967295) * -1);
    } else {
      b &= (a + b);
    }
    a = i;
    a += a;
  }
  if (b > (a + b)) {
    c |= (b + c);
  } else {
    c = (b ^ (xs[Math.abs(c) % 5] ?? 65536));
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
