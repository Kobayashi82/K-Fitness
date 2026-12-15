# Abre K-Cámara en el móvil conectado por cable y enseña en el navegador lo que ve. Sin cable: abrir la app a mano y
# entrar en la dirección que sale en su pantalla.
$adb = "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe"
& $adb -d shell am start -n net.kobayashi82.camara/.Principal | Out-Null
if ($LASTEXITCODE) { Write-Host 'No encuentro el móvil. Comprueba el cable y la depuración USB.'; exit 1 }
$ip = ((& $adb -d shell ip -4 addr show wlan0) -join ' ') -replace '^.*?inet ([0-9.]+)/.*$', '$1'
if ($ip -notmatch '^[0-9.]+$') { & $adb -d forward tcp:7120 tcp:7120 | Out-Null; $ip = '127.0.0.1' }
Start-Process "http://${ip}:7120/"
