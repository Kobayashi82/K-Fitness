# Deja un móvil Xiaomi solo para hacer de cámara: desactiva las apps que no hacen falta. No borra nada.
#   .\aligerar.ps1             desactivar          .\aligerar.ps1 -Deshacer     volver a activarlas
# No tocar nunca com.xiaomi.finddevice, com.miui.securitycenter, com.lbe.security.miui ni com.miui.core: sin ellas hay
# Xiaomi que no arrancan. Chrome se queda para poder bajar K-Cámara con el código QR.
param([string]$Movil, [switch]$Deshacer)
$adb = "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe"
$cual = if ($Movil) { '-s', $Movil } else { , '-d' }
$apps = -split @'
com.facebook.appmanager com.facebook.services com.facebook.system com.netflix.partner.activation com.amazon.appmanager com.ebay.carrier
cn.wps.xiaomi.abroad.lite com.duokan.phone.remotecontroller com.facemoji.lite.xiaomi com.miui.android.fashiongallery
com.android.vending com.google.ar.core com.google.ar.lens com.google.android.apps.docs com.google.android.apps.photos com.google.android.apps.maps
com.google.android.apps.messaging com.google.android.apps.wellbeing com.google.android.apps.turbo com.google.android.youtube com.google.android.gm
com.google.android.contacts com.google.android.googlequicksearchbox com.google.android.projection.gearhead com.google.android.feedback
com.google.android.partnersetup com.google.android.printservice.recommendation com.google.android.marvin.talkback com.google.android.tts
com.google.android.gms.location.history com.google.android.syncadapters.calendar com.google.android.syncadapters.contacts
com.android.hotwordenrollment.okgoogle com.android.hotwordenrollment.xgoogle
com.mi.android.globalminusscreen com.mi.globalbrowser com.android.browser com.miui.analytics com.miui.msa.global com.miui.bugreport com.miui.calculator
com.miui.compass com.miui.fm com.miui.fmservice com.miui.hybrid com.miui.hybrid.accessory com.miui.miservice com.miui.mishare.connectivity
com.miui.notes com.miui.phrase com.miui.player com.miui.videoplayer com.miui.screenrecorder com.miui.touchassistant com.miui.vsimcore
com.miui.weather2 com.miui.yellowpage com.miui.cloudbackup com.miui.cleanmaster com.miui.gallery com.android.soundrecorder
com.xiaomi.discover com.xiaomi.glgm com.xiaomi.joyose com.xiaomi.mipicks com.xiaomi.midrop com.xiaomi.miplay_client com.xiaomi.payment
com.xiaomi.scanner com.xiaomi.simactivate.service com.xiaomi.upnp com.xiaomi.calendar com.android.calendar
com.google.android.apps.googleassistant com.google.android.apps.walletnfcrel com.google.android.apps.subscriptions.red com.google.android.apps.restore
com.google.android.calendar com.google.android.contactkeys com.mi.healthglobal com.miui.cleaner com.miui.mediaeditor com.miui.extraphoto com.xiaomi.barrage
'@
# Al quitar Facemoji, Android pasa solo al teclado de Google, si está.
$puestas = (& $adb $cual shell pm list packages) -replace '^package:', '' | ForEach-Object Trim
if ('com.google.android.inputmethod.latin' -notin $puestas) { $apps = $apps | Where-Object { $_ -ne 'com.facemoji.lite.xiaomi' } }
if (-not $puestas) { Write-Host 'No encuentro el móvil. Comprueba el cable y la depuración USB.'; exit 1 }
$bien = 0
foreach ($a in $apps | Where-Object { $_ -in $puestas }) {
    $r = (& $adb $cual shell $(if ($Deshacer) { "pm enable $a" } else { "pm disable-user --user 0 $a" })) -join ' '
    if ($r -match 'new state') { $bien++ } else { Write-Host "No ha querido: $a" }
}
Write-Host "$bien apps $(if ($Deshacer) { 'activadas' } else { 'desactivadas' })."
