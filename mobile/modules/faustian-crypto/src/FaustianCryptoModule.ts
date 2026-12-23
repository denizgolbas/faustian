import { requireOptionalNativeModule } from 'expo';

export interface FaustianCryptoNative {
  publicKey(priv: Uint8Array): Uint8Array;
  sharedSecret(priv: Uint8Array, pub: Uint8Array): Uint8Array;
  hkdf(ikm: Uint8Array, salt: Uint8Array, info: Uint8Array, length: number): Uint8Array;
  sha256(data: Uint8Array): Uint8Array;
  seal(key: Uint8Array, nonce: Uint8Array, plain: Uint8Array): Uint8Array;
  open(key: Uint8Array, nonce: Uint8Array, sealed: Uint8Array): Uint8Array | null;
}

/** CryptoKit on iOS; null on Android and in tests, where the app uses @noble instead. */
export default requireOptionalNativeModule<FaustianCryptoNative>('FaustianCrypto');
