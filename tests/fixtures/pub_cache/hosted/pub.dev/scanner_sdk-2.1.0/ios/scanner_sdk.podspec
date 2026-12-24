Pod::Spec.new do |s|
  s.name = 'scanner_sdk'
  s.dependency 'Flutter'
  s.dependency 'GoogleMLKit/BarcodeScanning', '~> 7.0.0'
  s.platform = :ios, '15.5'
end
