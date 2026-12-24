Pod::Spec.new do |s|
  s.name           = 'FaustianNet'
  s.version        = '0.0.1'
  s.summary        = 'S17 spike: iroh (faustian-net) for the Faustian phone app'
  s.license        = 'MIT OR Apache-2.0'
  s.author         = 'Faustian'
  s.homepage       = 'https://github.com/denizgolbas/faustian-v3'
  s.platforms      = { :ios => '16.0' }
  s.source         = { git: '' }
  s.static_framework = true
  s.dependency 'ExpoModulesCore'
  s.source_files = '*.swift'
  # Built by ../build-native.sh ios
  s.vendored_frameworks = 'FaustianNetFFI.xcframework'
  s.frameworks = 'SystemConfiguration', 'Security', 'Network', 'CoreFoundation'
  s.libraries = 'resolv'
end
