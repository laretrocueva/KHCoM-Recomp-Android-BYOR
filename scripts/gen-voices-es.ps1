$ErrorActionPreference = "Stop"

$OutDir = "C:\Users\ThinkPad\.gemini\antigravity\scratch\khcom-recomp-android\android\assets\voices_es"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

# Load WinRT SpeechSynthesizer so we can use Pablo, Laura, and Helena (es-ES)
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Media.SpeechSynthesis.SpeechSynthesizer, Windows.Media.SpeechSynthesis, ContentType=WindowsRuntime]
$null = [Windows.Storage.Streams.DataReader, Windows.Storage.Streams, ContentType=WindowsRuntime]

$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
})[0]

function Await-WinRT($op, $resultType) {
    $netTask = $asTaskGeneric.MakeGenericMethod($resultType).Invoke($null, @($op))
    $netTask.Wait(-1) | Out-Null
    return $netTask.Result
}

$synth = New-Object Windows.Media.SpeechSynthesis.SpeechSynthesizer
$voices = [Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices

$pablo  = $voices | Where-Object { $_.DisplayName -match 'Pablo' }  | Select-Object -First 1
$laura  = $voices | Where-Object { $_.DisplayName -match 'Laura' }  | Select-Object -First 1
$helena = $voices | Where-Object { $_.DisplayName -match 'Helena' } | Select-Object -First 1

if (-not $pablo)  { $pablo  = $voices | Where-Object { $_.Language -match 'es' } | Select-Object -First 1 }
if (-not $laura)  { $laura  = $pablo }
if (-not $helena) { $helena = $laura }

Write-Host "Voices: Pablo=$($pablo.DisplayName), Laura=$($laura.DisplayName), Helena=$($helena.DisplayName)"

# Synthesize SSML clip to WAV with character pitch/rate and optional resample pitch-shift
function Gen-Voice($fileName, $voice, $pitchSsml, $rateSsml, $text) {
    $synth.Voice = $voice
    $ssml = "<speak version='1.0' xmlns='http://www.w3.org/2001/10/synthesis' xml:lang='es-ES'><prosody pitch='$pitchSsml' rate='$rateSsml'>$text</prosody></speak>"
    $stream = Await-WinRT ($synth.SynthesizeSsmlToStreamAsync($ssml)) ([Windows.Media.SpeechSynthesis.SpeechSynthesisStream])
    $size = [uint32]$stream.Size
    $reader = New-Object Windows.Storage.Streams.DataReader($stream.GetInputStreamAt(0))
    $null = Await-WinRT ($reader.LoadAsync($size)) ([uint32])
    $bytes = New-Object byte[] $size
    $reader.ReadBytes($bytes)
    $reader.Dispose()
    $stream.Dispose()

    $outPath = Join-Path $OutDir $fileName
    [System.IO.File]::WriteAllBytes($outPath, $bytes)
    Write-Host "  Generated $fileName ($size bytes)"
}

# Sora (energetic teen male es-ES)
Gen-Voice "sora_attack1.wav"  $pablo "+18%" "+15%" "¡Toma esto!"
Gen-Voice "sora_attack2.wav"  $pablo "+16%" "+18%" "¡Allá voy!"
Gen-Voice "sora_attack3.wav"  $pablo "+15%" "+15%" "¡Atrás!"
Gen-Voice "sora_fire.wav"     $pablo "+20%" "+12%" "¡Piro!"
Gen-Voice "sora_blizzard.wav" $pablo "+16%" "+10%" "¡Hielo!"
Gen-Voice "sora_thunder.wav"  $pablo "+20%" "+12%" "¡Electro!"
Gen-Voice "sora_cure.wav"     $pablo "+14%" "+5%"  "¡Cura!"
Gen-Voice "sora_sleight.wav"  $pablo "+22%" "+16%" "¡Hoja Veloz!"
Gen-Voice "sora_victory.wav"  $pablo "+18%" "+8%"  "¡Lo conseguimos!"
Gen-Voice "sora_friends.wav"  $pablo "+16%" "+4%"  "¡Mis amigos son mi poder!"

# Donald (high bright excitable voice)
Gen-Voice "donald_magic.wav"  $helena "+32%" "+20%" "¡Piro! ¡Allá va mi magia!"
Gen-Voice "donald_cure.wav"   $helena "+30%" "+15%" "¡Sora, toma una cura!"

# Goofy (warm lower friendly voice)
Gen-Voice "goofy_charge.wav"  $pablo "-22%" "-5%" "¡Allá vamos, Sora! ¡Cuidado!"

# Riku (cool calm teen male)
Gen-Voice "riku_darkness.wav" $pablo "-4%" "-4%" "No le temo a la oscuridad."

# Axel (wry confident tone)
Gen-Voice "axel_memorized.wav" $pablo "-8%" "+6%" "¿Te lo has grabado ya?"

# Naminé (soft gentle female)
Gen-Voice "namine_remember.wav" $laura "+6%" "-10%" "Sora... por favor, no me olvides."

# Marluxia (deep dramatic villain)
Gen-Voice "marluxia_castle.wav" $pablo "-24%" "-12%" "Bienvenido al Castillo del Olvido."

$synth.Dispose()
Write-Host "ALL SPANISH VOICE CLIPS GENERATED OK!"
