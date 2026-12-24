Pod::Spec.new do |s|
  s.name           = 'FaustianBackground'
  s.version        = '1.0.0'
  s.summary        = 'A little background time for the Faustian phone link'
  s.description    = 'Asks UIKit for background time when the app leaves the screen, so the link can finish what it hears.'
  s.author         = ''
  s.homepage       = 'https://docs.expo.dev/modules/'
  s.platforms      = { :ios => '16.4' }
  s.source         = { git: '' }
  s.static_framework = true

  s.dependency 'ExpoModulesCore'

  s.pod_target_xcconfig = {
    'DEFINES_MODULE' => 'YES',
  }

  s.source_files = "**/*.{h,m,mm,swift,hpp,cpp}"
end
