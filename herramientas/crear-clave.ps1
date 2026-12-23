# Crea en este PC la clave que firma las actualizaciones de Enchufa y ayuda a guardarla en GitHub.
# La clave privada y su contraseña no se muestran, no se envían a ningún sitio y no salen de la carpeta elegida:
# solo pasan por el portapapeles, fuera del historial, cuando toca pegarlas en GitHub.
# No instala nada: descarga las herramientas de npm, comprueba su huella y las borra al terminar.
param(
    [string]$Carpeta = (Join-Path $env:USERPROFILE 'Claves-Enchufa'),
    [string]$Publica = $PSScriptRoot,
    [string]$Prueba   # Solo para las pruebas automáticas: contraseña de una clave de usar y tirar.
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$paquetes = @(
    @{ url = 'https://registry.npmjs.org/node-win-x64/-/node-win-x64-24.11.1.tgz'; destino = 'node'
       huella = '3050984422f766e24c3178d377825fa4b6b6ac8cb2ab86fa47cedfcf39f75cae646f863a415e9561a41195a74bb5b6f528fad5cddb0a1b01c1942a1c5a7fc27f' },
    @{ url = 'https://registry.npmjs.org/@tauri-apps/cli/-/cli-2.13.1.tgz'; destino = 'node_modules\@tauri-apps\cli'
       huella = 'bd667058a4289d8563f36296c4b5d77d8e2feb06a8e77b7ec85683bf07bec2276ca31ed4276c8997333f44a3c54728cd001920f514c6ea6ed0a6b999bb21e4ee' },
    @{ url = 'https://registry.npmjs.org/@tauri-apps/cli-win32-x64-msvc/-/cli-win32-x64-msvc-2.13.1.tgz'; destino = 'node_modules\@tauri-apps\cli-win32-x64-msvc'
       huella = '151e5eead8b934a431a2af1f67708860783ebd7213a1e2eaa19ad69b116f2f845ec5f292cdd5ef9bfd5906d8d260be84119a17a981a7fe22f3c544fa0ab1c915' }
)
$secretos = 'https://github.com/z115666/enchufa/settings/secrets/actions'
$clave = Join-Path $Carpeta 'enchufa.key'
$obra = Join-Path ([IO.Path]::GetTempPath()) ('enchufa-' + [Guid]::NewGuid().ToString('N'))

function Titulo($t) { Write-Host ''; Write-Host $t -ForegroundColor Cyan }

# Copia sin dejar rastro en el historial del portapapeles (Win+V) ni en el de la nube.
function Copiar($texto) {
    Add-Type -AssemblyName System.Windows.Forms
    $d = New-Object Windows.Forms.DataObject
    $d.SetText($texto)
    foreach ($f in 'ExcludeClipboardContentFromMonitorProcessing', 'CanIncludeInClipboardHistory', 'CanUploadToCloudClipboard') {
        $d.SetData($f, (New-Object IO.MemoryStream (, [byte[]](0, 0, 0, 0))))
    }
    [Windows.Forms.Clipboard]::SetDataObject($d, $true)
    if ([Windows.Forms.Clipboard]::GetText() -cne $texto) { throw 'No he podido copiar la clave' }
}

function Tauri {
    & (Join-Path $obra 'node\bin\node.exe') (Join-Path $obra 'node_modules\@tauri-apps\cli\tauri.js') @args
}

try {
    Titulo '1 de 4. Preparo las herramientas (unos 40 MB)'
    foreach ($p in $paquetes) {
        $sitio = Join-Path $obra $p.destino
        New-Item -ItemType Directory -Force $sitio | Out-Null
        $tgz = Join-Path $obra 'paquete.tgz'
        Invoke-WebRequest -UseBasicParsing $p.url -OutFile $tgz
        if ((Get-FileHash $tgz -Algorithm SHA512).Hash -ne $p.huella) { throw "La descarga no coincide con su huella: $($p.url)" }
        & "$env:SystemRoot\System32\tar.exe" -xzf $tgz -C $sitio --strip-components=1
        if ($LASTEXITCODE -ne 0) { throw 'No he podido abrir el paquete descargado' }
    }
    $f = Get-AuthenticodeSignature (Join-Path $obra 'node\bin\node.exe')
    if ($f.Status -ne 'Valid' -or $f.SignerCertificate.Subject -notmatch 'O=OpenJS Foundation') { throw 'node.exe no lleva la firma de OpenJS Foundation' }
    Write-Host 'Huellas y firma correctas.'

    Titulo '2 de 4. Creo la clave'
    if (Test-Path $clave) {
        Write-Host "Ya existe $clave. No la toco y sigo con ella."
    } else {
        New-Item -ItemType Directory -Force $Carpeta | Out-Null
        # Solo tu usuario puede leer la carpeta.
        $permisos = New-Object Security.AccessControl.DirectorySecurity
        $permisos.SetAccessRuleProtection($true, $false)
        $permisos.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule ([Security.Principal.WindowsIdentity]::GetCurrent().User, 'FullControl', 'ContainerInherit, ObjectInherit', 'None', 'Allow')))
        (Get-Item $Carpeta).SetAccessControl($permisos)
        # Con Start-Process la herramienta usa la consola directamente y la contraseña no pasa por este guion.
        $orden = '"' + (Join-Path $obra 'node_modules\@tauri-apps\cli\tauri.js') + '" signer generate -w "' + $clave + '"'
        if ($Prueba) { $orden += " --ci -p $Prueba" } else {
            Write-Host 'Te pide una contraseña dos veces. Al escribir no se ve nada: es normal.'
            Write-Host 'Usa una nueva y larga, y guárdala YA en tu gestor de contraseñas.' -ForegroundColor Yellow
        }
        $h = Start-Process (Join-Path $obra 'node\bin\node.exe') $orden -NoNewWindow -Wait -PassThru
        if ($h.ExitCode -ne 0 -or -not (Test-Path $clave)) { throw 'No se ha creado la clave' }
    }

    Titulo '3 de 4. Compruebo que firma'
    $muestra = Join-Path $obra 'muestra.txt'
    Set-Content $muestra 'Enchufa'
    $bien = $false
    foreach ($i in 1..3) {
        if ($Prueba) { $c = $Prueba } else {
            $c = [Net.NetworkCredential]::new('', (Read-Host 'Escribe otra vez la contraseña de la clave' -AsSecureString)).Password
        }
        if ($c) {
            $env:TAURI_SIGNING_PRIVATE_KEY = [IO.File]::ReadAllText($clave).Trim()
            $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $c
            $ErrorActionPreference = 'Continue'
            Tauri signer sign $muestra *> $null
            $bien = $LASTEXITCODE -eq 0 -and (Test-Path "$muestra.sig")
            $ErrorActionPreference = 'Stop'
            Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD
        }
        $c = $null
        if ($bien) { break }
        Write-Host 'Esa contraseña no abre la clave.' -ForegroundColor Yellow
    }
    if (-not $bien) { throw "La clave no se ha podido comprobar. Si has olvidado la contraseña y aún no la has subido a GitHub, borra $Carpeta y empieza otra vez" }
    Copy-Item "$clave.pub" (Join-Path $Publica 'clave-publica.txt') -Force
    Write-Host 'La clave funciona.'

    $texto = [IO.File]::ReadAllText($clave).Trim()
    Copiar $texto
    if ($Prueba) { [Windows.Forms.Clipboard]::Clear() } else {
        Titulo '4 de 4. Guárdala en GitHub: son dos secretos'
        Write-Host 'Abro la lista de secretos en tu navegador.'
        Write-Host ''
        Write-Host 'PRIMERO, LA CLAVE' -ForegroundColor Cyan
        Write-Host '   Si TAURI_SIGNING_PRIVATE_KEY ya está en la lista, pulsa su lápiz.'
        Write-Host '   Si no está, pulsa "New repository secret" y ponle ese nombre.'
        Write-Host '   En el valor NO escribas nada: pega con Ctrl+V. Ya la he copiado.'
        Write-Host "   Comprueba que lo pegado empieza por dW50cnVzdGVk y es muy largo ($($texto.Length) caracteres)." -ForegroundColor Yellow
        Start-Process $secretos
        Read-Host 'Cuando esté guardado, pulsa Intro aquí' | Out-Null
        [Windows.Forms.Clipboard]::Clear()
        Write-Host ''
        Write-Host 'SEGUNDO, LA CONTRASEÑA' -ForegroundColor Cyan
        Write-Host '   Igual, pero con el nombre TAURI_SIGNING_PRIVATE_KEY_PASSWORD.'
        Write-Host '   Aquí sí va la contraseña, la misma que has escrito antes.'
        Read-Host 'Cuando esté guardado, pulsa Intro aquí' | Out-Null
    }
    $texto = $null

    Titulo 'Hecho'
    Write-Host "Clave privada: $clave. No se la pases a nadie, tampoco a Claude."
    Write-Host 'Haz una copia fuera de este PC: si se pierde, los Enchufa ya instalados no podrán actualizarse solos.' -ForegroundColor Yellow
    Write-Host "Clave pública: $(Join-Path $Publica 'clave-publica.txt'). Esta sí se comparte."
} finally {
    if (Test-Path $obra) { Remove-Item $obra -Recurse -Force -ErrorAction SilentlyContinue }
}
