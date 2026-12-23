// The phone link's encryption from Apple's CryptoKit (docs/plans/mobile-app.md, "Encryption
// export compliance"): the same bytes as the hub's remote/crypto.js, checked in the app against
// extension/test/remote-vectors.json. Synchronous: each call is microseconds of work.
import CryptoKit
import ExpoModulesCore
import Foundation

public class FaustianCryptoModule: Module {
  public func definition() -> ModuleDefinition {
    Name("FaustianCrypto")

    Function("publicKey") { (priv: Data) throws -> Data in
      try Curve25519.KeyAgreement.PrivateKey(rawRepresentation: priv).publicKey.rawRepresentation
    }

    Function("sharedSecret") { (priv: Data, pub: Data) throws -> Data in
      let key = try Curve25519.KeyAgreement.PrivateKey(rawRepresentation: priv)
      let secret = try key.sharedSecretFromKeyAgreement(with: Curve25519.KeyAgreement.PublicKey(rawRepresentation: pub))
      return secret.withUnsafeBytes { Data($0) }
    }

    Function("hkdf") { (ikm: Data, salt: Data, info: Data, length: Int) -> Data in
      // RFC 5869: an empty salt is a block of zeros as long as the hash, as the hub passes it.
      let key = HKDF<SHA256>.deriveKey(
        inputKeyMaterial: SymmetricKey(data: ikm),
        salt: salt.isEmpty ? Data(count: 32) : salt,
        info: info,
        outputByteCount: length)
      return key.withUnsafeBytes { Data($0) }
    }

    Function("sha256") { (data: Data) -> Data in
      Data(SHA256.hash(data: data))
    }

    // Ciphertext followed by its 16-byte tag, as the hub's seal().
    Function("seal") { (key: Data, nonce: Data, plain: Data) throws -> Data in
      let box = try ChaChaPoly.seal(plain, using: SymmetricKey(data: key), nonce: ChaChaPoly.Nonce(data: nonce))
      return box.ciphertext + box.tag
    }

    // The plaintext, or nil when the tag does not match.
    Function("open") { (key: Data, nonce: Data, sealed: Data) -> Data? in
      guard sealed.count >= 16 else { return nil }
      do {
        let box = try ChaChaPoly.SealedBox(
          nonce: ChaChaPoly.Nonce(data: nonce),
          ciphertext: sealed.prefix(sealed.count - 16),
          tag: sealed.suffix(16))
        return try ChaChaPoly.open(box, using: SymmetricKey(data: key))
      } catch {
        return nil
      }
    }
  }
}
