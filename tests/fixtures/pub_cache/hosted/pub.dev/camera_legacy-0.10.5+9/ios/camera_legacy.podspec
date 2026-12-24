Pod::Spec.new do |s|
  s.name             = 'camera_legacy'
  s.version          = '0.0.1'
  s.source_files     = 'Classes/**/*.{h,m}'
  s.dependency 'Flutter'
  s.platform = :ios, '12.0'
end
