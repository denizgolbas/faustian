Pod::Spec.new do |s|
  s.name           = 'FaustianCrypto'
  s.version        = '1.0.0'
  s.summary        = 'CryptoKit for the Faustian phone link'
  s.description    = 'X25519, HKDF-SHA256, SHA-256 and ChaCha20-Poly1305 from CryptoKit.'
  s.author         = ''
  s.homepage       = 'https://docs.expo.dev/modules/'
  s.platforms      = { :ios => '16.4' }
  s.source         = { git: '' }
  s.static_framework = true

  s.dependency 'ExpoModulesCore'

  # Swift/Objective-C compatibility
  s.pod_target_xcconfig = {
    'DEFINES_MODULE' => 'YES',
  }

  s.source_files = "**/*.{h,m,mm,swift,hpp,cpp}"
end
