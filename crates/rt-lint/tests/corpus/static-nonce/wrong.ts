import { aead } from "rt:crypto";
const NONCE = Uint8Array.of(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
export function hide(key: Uint8Array, text: string): Uint8Array[] {
  return [
    aead.encrypt("aes-256-gcm", key, text, { nonce: NONCE }).ciphertext, // finds lint::static-nonce
    aead.encrypt("aes-256-gcm", key, text, { nonce: new Uint8Array(12) }).ciphertext, // finds lint::static-nonce
  ];
}
