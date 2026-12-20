param(
    [switch]$Byor
)
$ErrorActionPreference = "Stop"

$Root = "C:\Users\ThinkPad\.gemini\antigravity\scratch\khcom-recomp-android"
$Sdk  = "C:\Users\ThinkPad\.gemini\antigravity\scratch\.android-toolchain\sdk"
$Jdk  = "C:\Program Files\Microsoft\jdk-17.0.21.103-hotspot"
if (-not (Test-Path "$Jdk\bin\javac.exe")) {
    $Jdk = "C:\Users\ThinkPad\.gemini\antigravity\scratch\.android-toolchain\jdk17"
}

$BuildTools = "$Sdk\build-tools\34.0.0"
$AndroidJar = "$Sdk\platforms\android-34\android.jar"
$Aapt2      = "$BuildTools\aapt2.exe"
$D8         = "$BuildTools\d8.bat"
$ZipAlign   = "$BuildTools\zipalign.exe"
$ApkSigner  = "$BuildTools\apksigner.bat"
$Javac      = "$Jdk\bin\javac.exe"
$Keytool    = "$Jdk\bin\keytool.exe"

$env:JAVA_HOME = $Jdk

Write-Host "[1/6] Cross-compiling libkhcom_recomp.so (arm64-v8a)..."
Push-Location $Root
cargo build --release --target aarch64-linux-android -p khcom-android-jni
if ($LASTEXITCODE -ne 0) { throw "Cargo arm64 build failed" }
Pop-Location

$SoSrc = "$Root\target\aarch64-linux-android\release\libkhcom_recomp.so"
if (-not (Test-Path $SoSrc)) { throw "Missing $SoSrc" }

$BuildDir = "$Root\android\build"
if (Test-Path $BuildDir) { Remove-Item -Recurse -Force $BuildDir }
New-Item -ItemType Directory -Force -Path "$BuildDir\classes", "$BuildDir\dex", "$BuildDir\apk_stage\lib\arm64-v8a", "$BuildDir\apk_stage\assets" | Out-Null

Write-Host "[2/6] Compiling Java sources..."
$JavaFiles = Get-ChildItem "$Root\android\src" -Recurse -Filter "*.java" | Select-Object -ExpandProperty FullName
& $Javac -encoding UTF-8 -source 11 -target 11 -cp $AndroidJar -d "$BuildDir\classes" $JavaFiles
if ($LASTEXITCODE -ne 0) { throw "javac failed" }

Write-Host "[3/6] Converting bytecode to DEX (d8)..."
$ClassFiles = Get-ChildItem "$BuildDir\classes" -Recurse -Filter "*.class" | Select-Object -ExpandProperty FullName
& $D8 --min-api 24 --lib $AndroidJar --output "$BuildDir\dex" $ClassFiles
if ($LASTEXITCODE -ne 0) { throw "d8 failed" }

Write-Host "[4/6] Compiling resources & linking manifest (aapt2)..."
$BaseApk = "$BuildDir\base.apk"
$ResDir  = "$Root\android\res"
$ResFlat = "$BuildDir\res_flat.zip"
if (Test-Path $ResDir) {
    & $Aapt2 compile --dir $ResDir -o $ResFlat
    if ($LASTEXITCODE -ne 0) { throw "aapt2 compile failed" }
    & $Aapt2 link -I $AndroidJar --manifest "$Root\android\AndroidManifest.xml" -R $ResFlat --min-sdk-version 24 --target-sdk-version 34 -o $BaseApk
} else {
    & $Aapt2 link -I $AndroidJar --manifest "$Root\android\AndroidManifest.xml" --min-sdk-version 24 --target-sdk-version 34 -o $BaseApk
}
if ($LASTEXITCODE -ne 0) { throw "aapt2 link failed" }

Write-Host "[5/6] Adding classes.dex, libkhcom_recomp.so, and khcom_eu.gba..."
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$zip = [System.IO.Compression.ZipFile]::Open($BaseApk, [System.IO.Compression.ZipArchiveMode]::Update)
try {
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, "$BuildDir\dex\classes.dex", "classes.dex", [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
    # Native .so stored uncompressed (recommended for Android 6+ direct mmap & 4KB alignment)
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $SoSrc, "lib/arm64-v8a/libkhcom_recomp.so", [System.IO.Compression.CompressionLevel]::NoCompression) | Out-Null
    # Embedded ROM only when NOT building pure BYOR APK
    if (-not $Byor -and (Test-Path "$Root\rom\khcom_eu.gba")) {
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, "$Root\rom\khcom_eu.gba", "assets/khcom_eu.gba", [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
    }
    # Spanish (es-ES) Character Voice Pack (uncompressed so AssetFileDescriptor / SoundPool reads directly!)
    $VoiceDir = "$Root\android\assets\voices_es"
    if (Test-Path $VoiceDir) {
        Get-ChildItem $VoiceDir -Filter "*.wav" | ForEach-Object {
            [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $_.FullName, "assets/voices_es/$($_.Name)", [System.IO.Compression.CompressionLevel]::NoCompression) | Out-Null
        }
    }
} finally {
    $zip.Dispose()
}

Write-Host "[6/6] Aligning & signing APK..."
$AlignedApk = "$BuildDir\khcom-recomp-aligned.apk"
& $ZipAlign -f -p 4 $BaseApk $AlignedApk
if ($LASTEXITCODE -ne 0) { throw "zipalign failed" }

$Keystore = "$Root\android\debug.keystore"
if (-not (Test-Path $Keystore)) {
    & $Keytool -genkey -v -keystore $Keystore -storepass android -alias androiddebugkey -keypass android -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=KHCoMRecomp,O=Recomp,C=ES"
    if ($LASTEXITCODE -ne 0) { throw "keytool failed" }
}

$OutDir = "$Root\dist"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$FinalApk = if ($Byor) { "$OutDir\KHCoM-Recomp-BYOR-arm64.apk" } else { "$OutDir\KHCoM-Recomp-arm64.apk" }

& $ApkSigner sign --ks $Keystore --ks-pass pass:android --key-pass pass:android --ks-key-alias androiddebugkey --out $FinalApk $AlignedApk
if ($LASTEXITCODE -ne 0) { throw "apksigner sign failed" }

& $ApkSigner verify --print-certs $FinalApk
if ($LASTEXITCODE -ne 0) { throw "apksigner verify failed" }

$sizeMB = [math]::Round((Get-Item $FinalApk).Length / 1MB, 2)
Write-Host ""
Write-Host "SUCCESS! Signed Android APK ready: $FinalApk ($sizeMB MB)"
