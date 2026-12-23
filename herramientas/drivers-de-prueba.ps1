# Solo para la CI: fabrica cuatro drivers de mentira, firmados con un certificado de usar y tirar, y hace
# que esta máquina se fíe de él. No lo ejecutes en tu PC.
param([Parameter(Mandatory)][string]$Carpeta)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Este guion solo se usa en la CI' }
$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=Enchufa prueba' -CertStoreLocation Cert:\LocalMachine\My
$cer = Join-Path $env:RUNNER_TEMP 'prueba.cer'
Export-Certificate -Cert $cert -FilePath $cer | Out-Null
foreach ($a in 'Root', 'TrustedPublisher') { Import-Certificate -FilePath $cer -CertStoreLocation "Cert:\LocalMachine\$a" | Out-Null }
$bueno = "[Inst.NT.Services]`r`nAddService=,0x00000002"
# Un servicio cuyo fichero no existe: Windows lo acepta y el dispositivo no arranca.
$malo = "[Inst.NT.Services]`r`nAddService=EnchufaMalo,0x00000002,Malo`r`n[Malo]`r`nServiceType=1`r`nStartType=3`r`nErrorControl=1`r`nServiceBinary=%12%\enchufa-no-existe.sys"
foreach ($d in @('uno', '01/01/2025,1.0.0.0', $bueno), @('dos', '01/01/2026,2.0.0.0', $bueno), @('malo', '06/01/2026,3.0.0.0', $malo), @('tres', '07/01/2026,4.0.0.0', $bueno)) {
    $k = Join-Path $Carpeta $d[0]
    New-Item -ItemType Directory -Force $k | Out-Null
    $inf = @"
[Version]
Signature="`$WINDOWS NT`$"
Class=System
ClassGuid={4d36e97d-e325-11ce-bfc1-08002be10318}
Provider=%P%
DriverVer=$($d[1])
CatalogFile=prueba.cat
PnpLockdown=1
[Manufacturer]
%P%=Modelos,NTamd64
[Modelos.NTamd64]
%D%=Inst,Root\EnchufaPrueba
[Inst.NT]
$($d[2])
[Strings]
P="Enchufa prueba"
D="Dispositivo de prueba de Enchufa"
"@
    [IO.File]::WriteAllText("$k\prueba.inf", ($inf -replace "`r?`n", "`r`n"), [Text.Encoding]::ASCII)
    $inf2cat = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Recurse -Filter inf2cat.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($inf2cat) {
        & $inf2cat.FullName /driver:$k /os:10_X64
        if ($LASTEXITCODE -ne 0) { throw "inf2cat: $LASTEXITCODE" }
    } else {
        New-FileCatalog -Path "$k\prueba.inf" -CatalogFilePath "$k\prueba.cat" -CatalogVersion 2.0 | Out-Null
    }
    $f = Set-AuthenticodeSignature "$k\prueba.cat" -Certificate $cert -HashAlgorithm SHA256
    "$($d[0]): $($f.Status), inf2cat: $([bool]$inf2cat)"
}
