# Signing and notarizing the macOS builds

Without the secrets below, macOS builds are signed ad hoc: they run, but macOS blocks the first
launch of a downloaded copy until the quarantine flag is cleared. With them, the release workflow
signs every binary with your Developer ID under the hardened runtime and has Apple notarize the
app, so it opens on any Mac without a warning.

Everything here is done by the account holder, in the browser and Keychain Access. The values go
straight into the repository's secrets; nobody else needs to see them.

## 1. The Developer ID certificate

1. On developer.apple.com, open Certificates, Identifiers & Profiles → Certificates → +, and choose
   **Developer ID Application**. Follow its steps (a certificate signing request made in Keychain
   Access → Certificate Assistant → Request a Certificate From a Certificate Authority).
2. Download the certificate and double-click it, so it lands in your login keychain with its key.
3. In Keychain Access, find "Developer ID Application: …", select the certificate **and** its
   private key, and Export them as a `.p12` file with a strong password.
4. Turn it into one line of base64: `base64 -i Certificates.p12 | pbcopy`.

## 2. The App Store Connect API key (for notarization)

1. On appstoreconnect.apple.com, open Users and Access → Integrations → App Store Connect API →
   Team Keys, and make a key with the **Developer** role.
2. Note its **Key ID** and the **Issuer ID** shown above the list, and download `AuthKey_<id>.p8`
   (it can be downloaded only once).
3. Turn it into base64: `base64 -i AuthKey_<id>.p8 | pbcopy`.

## 3. The repository secrets

On GitHub, Settings → Secrets and variables → Actions → New repository secret, add:

| Secret | Value |
| --- | --- |
| `MACOS_CERT_P12_BASE64` | the base64 of the `.p12` |
| `MACOS_CERT_PASSWORD` | the `.p12` password |
| `APPLE_NOTARY_KEY_P8_BASE64` | the base64 of the `.p8` |
| `APPLE_NOTARY_KEY_ID` | the Key ID |
| `APPLE_NOTARY_ISSUER_ID` | the Issuer ID |

The next tag builds signed and notarized macOS releases. If notarization refuses the app, the
release job prints Apple's log, which names the file and the reason.

## Building signed on your own Mac

With the certificate in your keychain:

```sh
FAUSTIAN_SIGN_IDENTITY="Developer ID Application: <name> (<team>)" \
FAUSTIAN_NOTARY_KEY=~/keys/AuthKey_<id>.p8 FAUSTIAN_NOTARY_KEY_ID=<id> FAUSTIAN_NOTARY_ISSUER=<issuer> \
build/build.sh darwin-arm64
```

`FAUSTIAN_SIGN_HARDENED_ADHOC=1 build/build.sh darwin-arm64` signs ad hoc under the hardened
runtime, to check on a machine without a certificate that the app still runs that way.
