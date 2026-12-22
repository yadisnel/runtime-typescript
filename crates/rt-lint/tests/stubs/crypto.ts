interface Sealed {
  nonce: Uint8Array;
  ciphertext: Uint8Array;
}
function encrypt(_algorithm: string, key: Uint8Array, _text: string, options?: { nonce?: Uint8Array }): Sealed {
  return { nonce: options?.nonce ?? key, ciphertext: key };
}
export const aead = { encrypt };
function verify(_algorithm: string, key: Uint8Array, text: string, mac: Uint8Array): boolean {
  return key.length + text.length === mac.length;
}
export const hmac = { verify };
