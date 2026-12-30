// divergence: JD-121
// @environment
// A private key of RSA with three primes, the one of `rsa_three_primes_oaep_2048_sha1_mgf1sha1_test.json` of Wycheproof.

const KEY = [
  "MIIE8QIBADANBgkqhkiG9w0BAQEFAASCBNswggTXAgEBAoIBAQCHZbzzmTsmidXio2Zn9Rpx+WvYkBFbhJzlJ2jnDjDgM1kZvfF7",
  "JSr85v7HaToBQ8yK5K30VStPrBF8OZXoEx0mSq6Ijv+4VqIqyMA9/Knah/RlHDYDBq54SY0olvh05LyJAhokg0CNwmRN55KrHCiK",
  "N5nVYMzdqlgrxHQLtXA/96aKo8rGXXOgy71/mw9rHdX5pzBAjmW867NOX6Fr4C5RqVEHQomQCyaHytEpJI7Be/MCK0dRF9GH2DF2",
  "UyKMdj4fXjp+Ufn3dl05LQxrj5XuUiuRYT0s+Pu0VPEDKLsYJT6o595dUlXtmzcQE0FPSSdQ9/0P0SrnEec7TbTPRzy3AgMBAAEC",
  "gf9rhd/UxvSyWV00t/ToAApNEkZGAbyT12+OJQqpphtdijZRh9K9RXoqw0aRSOWt6EM6cCzn9Ye8cM9x8RYBUF+8IpKrRheamTH8",
  "LnB8YxCALhEBB3/c2zs4uud7qougNGealbd6diUzG5q3cLqIhc2HM6ZeQbKWs4IamJLa2zzAP8lNiIvmjIQG41Ui2IX3i4mS4ECv",
  "+LSviuKshgz5+bpqazT3h9Y9HFIECcJKSGCky/tpnG97JNUQhdJUWN7feLZeKC2TyV73Hfm91rCIdvkRvqT9p1dFb4aSY49qmdC6",
  "slBnidf86htlCENlPueEZsjed3q4ZIgnQi+tAEPHCAECVgTJH6e8oIc9mQBrlJJs5U7+wufnW104MekO2GN89xEspl1Jocmkjhy5",
  "mC45I6vx+FhtCD6CVE30fsuEPfa7xlzcp7Qgc3MfohiCE2ceX8jxkEw6jo0lAlYEnETr1V4wJJSGg1HbmAqOUEqsQ2tb+/UsKp+b",
  "W6Oef4h+f+5kDlIya3F6WSSwGZiF65ZGG+G792Kmlrg18aqsQS1dYKT6W5fMT+dLVxepNcr6tVPrqwJWAU6FtUB9ONBqAcJeXCkd",
  "6BcKU1ZKDUc14aRrE6dgszDU8G4VnkCviUpoMl7pzZ6RqFuFP8RIjsyu/pVKch/Nxzd9F2MxAwNlOHn0IFkb4HuNYjMvD30CVgNJ",
  "rZzAvDp427JRU77V3jE+8QGH0rf2JhEpFEkmQLh3Gk+by9VuoQ9zr6kgiRlMJ4jZSIEWwRPah29lbFiLzrqogEFm+j/PsaDyGm+P",
  "3D+/LNE9HmuhAlYBG5IUAeXKR+1uQoF/4fybj5SUoTmta8PhVFVc+oTdFTsQM8AMbaf/mMwU4Uwp0rPaSJRAYFyR07g92N/xcqEp",
  "EvQ1Myg0AcqOiQq2or7Vlyhfa3pzGzCCAQwwggEIAlYGIvmWMg/g95+pCXmislDHS4vE2YzohJiwZVqIHEOgcbJOq/avQGa+WUB8",
  "ScXTdJoZ4VCTqZ37sVBNc6gKvnmsEmEixSNLumP5wHtgniiGQvmZJHryAQJWBE3LVrfNwy5o4BkxIhaF6QDnCiy6UumMXUr4b7XD",
  "CGg1ck/RN6CnbqESRRlIkcGZwsTvymCP2NLHS0rudHqaw0AwuD4jPx1+uM9yuJS0P1YB0JJxWAECVgTeS7KeBbCmLhqbddJLQabA",
  "5yWMNMM7rzuH6CU+mEJOHhqUrlzZsC/DsmItnbF/YfiffTcLGcj1a1F3LVzOpSf+rAkZ5XnrqQ/+AVDwZPoRdxVlxoCo",
].join("");

export async function run(): Promise<string> {
  const der = Uint8Array.from(atob(KEY), (char) => char.charCodeAt(0));
  try {
    const algorithm = { name: "RSA-OAEP", hash: "SHA-256" };
    return (await crypto.subtle.importKey("pkcs8", der, algorithm, false, ["decrypt"])).type;
  } catch (error) {
    return error instanceof DOMException ? error.name : String(error);
  }
}

console.log(await run());
