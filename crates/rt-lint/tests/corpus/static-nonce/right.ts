import { aead } from "rt:crypto";
export function hide(key: Uint8Array, text: string, nonce: Uint8Array): Uint8Array[] {
  return [
    aead.encrypt("aes-256-gcm", key, text).ciphertext,
    aead.encrypt("aes-256-gcm", key, text, { nonce: nonce }).ciphertext,
    aead.encrypt("aes-256-gcm", key, text, { nonce }).ciphertext,
  ];
}
