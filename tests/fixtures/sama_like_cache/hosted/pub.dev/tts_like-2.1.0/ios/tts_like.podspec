Pod::Spec.new do |s|
  s.name             = 'tts_like'
  s.version          = '2.1.0'
  s.summary          = 'Text to speech.'
  s.source_files     = 'Classes/**/*'
  s.dependency 'Flutter'
  s.platform         = :ios, '12.0'
  s.swift_version    = '5.0'
end
