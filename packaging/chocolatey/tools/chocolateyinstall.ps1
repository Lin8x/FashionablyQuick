$ErrorActionPreference = 'Stop'
$packageArgs = @{
  packageName    = 'fashionablyquick'
  fileType       = 'exe'
  url64bit       = 'https://github.com/Lin8x/FashionablyQuick/releases/download/v@VERSION@/FashionablyQuick-Windows-x64-setup.exe'
  checksum64     = '@SHA256:FashionablyQuick-Windows-x64-setup.exe@'
  checksumType64 = 'sha256'
  silentArgs     = '/S'
  validExitCodes = @(0)
}
Install-ChocolateyPackage @packageArgs
