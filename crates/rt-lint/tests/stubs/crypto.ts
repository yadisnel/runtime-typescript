interface Sealed {
  nonce: Uint8Array;
  ciphertext: Uint8Array;
}
function encrypt(_algorithm: string, key: Uint8Array, _text: string, options?: { nonce?: Uint8Array }): Sealed {
  return { nonce: options?.nonce ?? key, ciphertext: key };
}
export const aead = { encrypt };
