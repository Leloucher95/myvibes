#Requires -Version 5.1
<#
.SYNOPSIS
  Moteur de recherche et de téléchargement musical « immersion audio » (yt-dlp + FFmpeg).
.DESCRIPTION
  Lancé par telechargeur-complet.bat (Windows PowerShell 5.1, présent par défaut sous Windows 10/11).
  Principe : ne JAMAIS annoncer un format qui n'est pas réellement dans le flux.
    - avant téléchargement : classement d'après les métadonnées de flux exposées par yt-dlp ;
    - après téléchargement : le format affiché vient de ffprobe (source de vérité).
  Aucun contournement de DRM, de connexion ou d'abonnement : aucun cookie n'est utilisé.
  Fichier à enregistrer en UTF-8 AVEC BOM (indispensable pour Windows PowerShell 5.1).
  Auto-test : powershell -File Immersion.ps1 -SelfTest
#>
[CmdletBinding()]
param(
    [string]$DataDir = '',
    [string]$YtDlp = '',
    [string]$FfDir = '',
    [switch]$Deno,
    [switch]$SelfTest,
    [switch]$NoMain,
    [string]$FfmpegPath = '',
    [string]$FfprobePath = ''
)

$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'
$script:UTF8 = New-Object System.Text.UTF8Encoding($false)
try { [Console]::OutputEncoding = $script:UTF8 } catch {}
try { [Console]::InputEncoding = $script:UTF8 } catch {}
$OutputEncoding = $script:UTF8

# ---------------------------------------------------------------------------
# 0. Chemins et état global
# ---------------------------------------------------------------------------
$root = $PSScriptRoot
if (-not $root) { $root = (Get-Location).Path }
if (-not $DataDir) { $DataDir = Join-Path $root 'Telechargeur_Data' }
$script:Dir = @{
    Data  = $DataDir
    Bin   = (Join-Path $DataDir 'bin')
    Music = (Join-Path $DataDir 'Musique')
    Cfg   = (Join-Path $DataDir 'Config')
    Log   = (Join-Path $DataDir 'Logs')
    Tmp   = (Join-Path $DataDir 'Temp')
}
$script:Liste = Join-Path $DataDir 'liens_a_telecharger.txt'
$script:SetFile = Join-Path $script:Dir.Cfg 'reglages.json'
$script:HistFile = Join-Path $script:Dir.Cfg 'historique.jsonl'
$script:YTDLP = $YtDlp
if (-not $script:YTDLP) { $script:YTDLP = Join-Path $script:Dir.Bin 'yt-dlp.exe' }
$script:FfLoc = $FfDir
if (-not $script:FfLoc) { $script:FfLoc = $script:Dir.Bin }
$script:FFMPEG = $FfmpegPath
if (-not $script:FFMPEG) { $script:FFMPEG = Join-Path $script:FfLoc 'ffmpeg.exe' }
$script:FFPROBE = $FfprobePath
if (-not $script:FFPROBE) { $script:FFPROBE = Join-Path $script:FfLoc 'ffprobe.exe' }
$script:UseDeno = $Deno.IsPresent
$script:ExtraYtArgs = @()
$script:Set = $null

$script:Modes = @('Immersion', 'Lossless', 'HauteQualite', 'Manuel')
$script:ModeNames = @{ Immersion = 'Immersion maximale'; Lossless = 'Lossless'; HauteQualite = 'Haute qualité'; Manuel = 'Manuel' }
$script:ModeHelp = @{
    Immersion    = 'Formats réellement spatiaux d''abord, puis la meilleure qualité disponible'
    Lossless     = 'Sans perte d''abord (FLAC, ALAC, WAV), jamais de fausse conversion'
    HauteQualite = 'Meilleur flux natif, sans réencodage, stéréo de préférence'
    Manuel       = 'Vous choisissez parmi toutes les versions trouvées'
}
$script:SetDefault = [ordered]@{ Mode = 'Immersion'; Notify = $true; Candidates = 4; Include8D = $true; SoundCloud = $true; Confirm = $true }

# ---------------------------------------------------------------------------
# 1. Outils généraux
# ---------------------------------------------------------------------------
function Test-Interactive { return (-not [Console]::IsInputRedirected -and -not [Console]::IsOutputRedirected) }

function Get-Width {
    $w = 100
    try { $w = [Console]::WindowWidth } catch {}
    if ($w -lt 60) { $w = 60 }
    if ($w -gt 118) { $w = 118 }
    return ($w - 2)
}

function Say {
    param([string]$Text = '', [string]$Color = 'Gray', [switch]$NoNewline)
    if ($NoNewline) { Write-Host $Text -ForegroundColor $Color -NoNewline } else { Write-Host $Text -ForegroundColor $Color }
}

function Cut {
    param([string]$S, [int]$N)
    if ($null -eq $S) { return '' }
    if ($N -lt 1) { return '' }
    if ($S.Length -le $N) { return $S }
    if ($N -le 1) { return $S.Substring(0, 1) }
    return ($S.Substring(0, $N - 1) + '…')
}

function Format-Duration {
    param([double]$Sec)
    if ($Sec -le 0) { return '--:--' }
    $t = [TimeSpan]::FromSeconds([Math]::Round($Sec))
    if ($t.TotalHours -ge 1) { return ('{0}:{1:00}:{2:00}' -f [int][Math]::Floor($t.TotalHours), $t.Minutes, $t.Seconds) }
    return ('{0}:{1:00}' -f [int][Math]::Floor($t.TotalMinutes), $t.Seconds)
}

function Format-Size {
    param([double]$Bytes)
    if ($Bytes -ge 1GB) { return ('{0:N2} Go' -f ($Bytes / 1GB)) }
    if ($Bytes -ge 1MB) { return ('{0:N1} Mo' -f ($Bytes / 1MB)) }
    if ($Bytes -ge 1KB) { return ('{0:N0} Ko' -f ($Bytes / 1KB)) }
    return ('{0:N0} o' -f $Bytes)
}

function ConvertTo-Dbl {
    param([string]$S)
    $r = 0.0
    if ([double]::TryParse($S, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$r)) { return $r }
    return 0.0
}

# Lecture tolérante d'un dictionnaire (JavaScriptSerializer / hashtable) ou d'un objet
function Get-Val {
    param($Obj, [string]$Key, $Default = $null)
    if ($null -eq $Obj) { return $Default }
    if ($Obj -is [System.Collections.IDictionary]) {
        # Dictionary<string,object> (JavaScriptSerializer) : .Contains() n'existe pas, on passe par Keys
        if ($Obj.Keys -ccontains $Key) {
            $v = $Obj[$Key]
            if ($null -ne $v) { return $v }
        }
        return $Default
    }
    $p = $Obj.PSObject.Properties[$Key]
    if ($null -ne $p -and $null -ne $p.Value) { return $p.Value }
    return $Default
}

# Windows PowerShell 5.1 limite ConvertFrom-Json à ~2 Mo : on passe par JavaScriptSerializer
function ConvertFrom-JsonLarge {
    param([string]$Json)
    if ([string]::IsNullOrWhiteSpace($Json)) { return $null }
    try {
        Add-Type -AssemblyName System.Web.Extensions -ErrorAction Stop
        $s = New-Object System.Web.Script.Serialization.JavaScriptSerializer
        $s.MaxJsonLength = [int]::MaxValue
        $s.RecursionLimit = 200
        return $s.DeserializeObject($Json)
    } catch {
        try { return ($Json | ConvertFrom-Json) } catch { return $null }
    }
}

# Quoting d'un argument selon les règles de ligne de commande Windows
function ConvertTo-ArgString {
    param([string]$A)
    if ($A -eq '') { return '""' }
    if ($A -notmatch '[\s"]') { return $A }
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append('"')
    $bs = 0
    foreach ($ch in $A.ToCharArray()) {
        if ($ch -eq '\') { $bs++ }
        elseif ($ch -eq '"') { [void]$sb.Append(('\' * ($bs * 2 + 1))); [void]$sb.Append('"'); $bs = 0 }
        else {
            if ($bs -gt 0) { [void]$sb.Append(('\' * $bs)); $bs = 0 }
            [void]$sb.Append($ch)
        }
    }
    if ($bs -gt 0) { [void]$sb.Append(('\' * ($bs * 2))) }
    [void]$sb.Append('"')
    return $sb.ToString()
}

function ConvertTo-SafeName {
    param([string]$S, [int]$Max = 80)
    $s = "$S"
    $s = $s -replace '[<>:"/\\|?*\x00-\x1f]', '_'
    $s = $s -replace '\s+', ' '
    $s = $s.Trim().TrimEnd('.', ' ')
    if ($s -match '^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(\..*)?$') { $s = '_' + $s }
    if ($s.Length -gt $Max) { $s = $s.Substring(0, $Max).TrimEnd('.', ' ') }
    if (-not $s) { $s = '_' }
    return $s
}

function Remove-Diacritics {
    param([string]$S)
    $n = "$S".Normalize([Text.NormalizationForm]::FormD)
    $sb = New-Object System.Text.StringBuilder
    foreach ($c in $n.ToCharArray()) {
        if ([Globalization.CharUnicodeInfo]::GetUnicodeCategory($c) -ne [Globalization.UnicodeCategory]::NonSpacingMark) { [void]$sb.Append($c) }
    }
    return $sb.ToString().Normalize([Text.NormalizationForm]::FormC)
}

# Clé « simple » : minuscules, sans accents, sans ponctuation (pour la pertinence)
function Get-PlainKey {
    param([string]$S)
    $s = (Remove-Diacritics "$S").ToLowerInvariant()
    $s = $s -replace '[^\p{L}\p{N}]+', ' '
    return ($s -replace '\s+', ' ').Trim()
}

# Clé de dédoublonnage : idem, mais sans le contenu entre parenthèses/crochets
function Get-NormKey {
    param([string]$S)
    $s = "$S" -replace '\([^)]*\)|\[[^\]]*\]', ' '
    return (Get-PlainKey $s)
}

function Write-Log {
    param([string]$Msg)
    try {
        $f = Join-Path $script:Dir.Log ((Get-Date -Format 'yyyyMMdd') + '.log')
        [IO.File]::AppendAllText($f, ('[{0}] {1}' -f (Get-Date -Format 'HH:mm:ss'), $Msg) + "`r`n", $script:UTF8)
    } catch {}
}

# ---------------------------------------------------------------------------
# 2. Exécution des outils externes (sans fenêtre, UTF-8, sans blocage)
# ---------------------------------------------------------------------------
function New-Proc {
    param([string]$Exe, [string[]]$Arguments)
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $Exe
    $psi.Arguments = (@($Arguments | ForEach-Object { ConvertTo-ArgString ([string]$_) }) -join ' ')
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.RedirectStandardInput = $true
    $psi.StandardOutputEncoding = $script:UTF8
    $psi.StandardErrorEncoding = $script:UTF8
    $p = New-Object System.Diagnostics.Process
    $p.StartInfo = $psi
    [void]$p.Start()
    try { $p.StandardInput.Close() } catch {}
    return $p
}

function Invoke-Tool {
    param([string]$Exe, [string[]]$Arguments, [int]$TimeoutSec = 120)
    try {
        $p = New-Proc $Exe $Arguments
        $o = $p.StandardOutput.ReadToEndAsync()
        $e = $p.StandardError.ReadToEndAsync()
        $to = $false
        if (-not $p.WaitForExit($TimeoutSec * 1000)) { $to = $true; try { $p.Kill() } catch {} }
        $p.WaitForExit()
        return [pscustomobject]@{ Code = $p.ExitCode; Out = $o.Result; Err = $e.Result; TimedOut = $to }
    } catch {
        return [pscustomobject]@{ Code = -1; Out = ''; Err = $_.Exception.Message; TimedOut = $false }
    }
}

# Plusieurs commandes en parallèle limité (RAM/CPU maîtrisés) ; résultats dans l'ordre
function Invoke-ToolPool {
    param([string]$Exe, [object[]]$ArgSets, [int]$Parallel = 3, [int]$TimeoutSec = 120, [scriptblock]$OnDone)
    $n = $ArgSets.Count
    $res = New-Object object[] $n
    $run = @{}
    $next = 0
    $done = 0
    while ($done -lt $n) {
        while ($next -lt $n -and $run.Count -lt $Parallel) {
            try {
                $p = New-Proc $Exe ([string[]]$ArgSets[$next])
                $run[$next] = @{ P = $p; O = $p.StandardOutput.ReadToEndAsync(); E = $p.StandardError.ReadToEndAsync(); T0 = Get-Date }
            } catch {
                $res[$next] = [pscustomobject]@{ Code = -1; Out = ''; Err = $_.Exception.Message; TimedOut = $false }
                $done++
            }
            $next++
        }
        foreach ($k in @($run.Keys)) {
            $r = $run[$k]
            $late = (((Get-Date) - $r.T0).TotalSeconds -gt $TimeoutSec)
            if ($r.P.HasExited -or $late) {
                if ($late -and -not $r.P.HasExited) { try { $r.P.Kill() } catch {} }
                $r.P.WaitForExit()
                $res[$k] = [pscustomobject]@{ Code = $r.P.ExitCode; Out = $r.O.Result; Err = $r.E.Result; TimedOut = ($late -and $r.P.ExitCode -ne 0) }
                $run.Remove($k)
                $done++
                if ($OnDone) { & $OnDone $done $n }
            }
        }
        if ($run.Count -gt 0) { Start-Sleep -Milliseconds 120 }
    }
    return $res
}

# Lecture ligne à ligne de la sortie (progression) ; la sortie d'erreur est collectée à part
function Invoke-ToolStream {
    param([string]$Exe, [string[]]$Arguments, [scriptblock]$OnLine, $State)
    $p = New-Proc $Exe $Arguments
    $e = $p.StandardError.ReadToEndAsync()
    while ($true) {
        $line = $p.StandardOutput.ReadLine()
        if ($null -eq $line) { break }
        & $OnLine $line $State
    }
    $p.WaitForExit()
    return [pscustomobject]@{ Code = $p.ExitCode; Err = $e.Result }
}

function Get-YtBaseArgs {
    $a = @('--encoding', 'utf-8', '--no-warnings', '--no-playlist')
    if ($script:UseDeno) { $a += @('--js-runtimes', 'deno') }
    $a += $script:ExtraYtArgs
    return $a
}

# ---------------------------------------------------------------------------
# 3. Réglages, historique, bibliothèque
# ---------------------------------------------------------------------------
function Get-Settings {
    $s = @{}
    foreach ($k in $script:SetDefault.Keys) { $s[$k] = $script:SetDefault[$k] }
    if (Test-Path -LiteralPath $script:SetFile) {
        try {
            $j = Get-Content -LiteralPath $script:SetFile -Raw -Encoding UTF8 | ConvertFrom-Json
            foreach ($k in @($s.Keys)) { if ($null -ne $j.PSObject.Properties[$k]) { $s[$k] = $j.$k } }
        } catch {}
    }
    if ($script:Modes -notcontains "$($s.Mode)") { $s.Mode = 'Immersion' }
    return $s
}

function Save-Settings {
    try { [IO.File]::WriteAllText($script:SetFile, ($script:Set | ConvertTo-Json), $script:UTF8) } catch {}
}

function Add-HistoryLog {
    param($Rec)
    try { [IO.File]::AppendAllText($script:HistFile, (($Rec | ConvertTo-Json -Compress -Depth 4) + "`r`n"), $script:UTF8) } catch {}
}

function Read-HistoryLog {
    param([int]$Last = 0)
    if (-not (Test-Path -LiteralPath $script:HistFile)) { return @() }
    $lines = @(Get-Content -LiteralPath $script:HistFile -Encoding UTF8)
    if ($Last -gt 0 -and $lines.Count -gt $Last) { $lines = $lines[($lines.Count - $Last)..($lines.Count - 1)] }
    $out = New-Object System.Collections.ArrayList
    foreach ($l in $lines) {
        if ($l -and $l.Trim()) { try { [void]$out.Add(($l | ConvertFrom-Json)) } catch {} }
    }
    return $out.ToArray()
}

# Meilleure entrée de la bibliothèque pour une clé (fichier encore présent)
function Find-InLibrary {
    param([string]$Key)
    $best = $null
    foreach ($h in @(Read-HistoryLog)) {
        if ("$($h.Status)" -eq 'ok' -and "$($h.Key)" -eq $Key -and $h.Path -and (Test-Path -LiteralPath "$($h.Path)")) {
            if ($null -eq $best -or (([int]$h.Spatial * 10 + [int]$h.Quality) -gt ([int]$best.Spatial * 10 + [int]$best.Quality))) { $best = $h }
        }
    }
    return $best
}

function Send-Toast {
    param([string]$Title, [string]$Text)
    if (-not $script:Set -or -not $script:Set.Notify) { return }
    try {
        [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
        $tpl = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02)
        $nodes = $tpl.GetElementsByTagName('text')
        [void]$nodes.Item(0).AppendChild($tpl.CreateTextNode($Title))
        [void]$nodes.Item(1).AppendChild($tpl.CreateTextNode($Text))
        $audio = $tpl.CreateElement('audio')
        $audio.SetAttribute('silent', 'true')
        [void]$tpl.DocumentElement.AppendChild($audio)
        $toast = [Windows.UI.Notifications.ToastNotification]::new($tpl)
        $appId = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
        [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($appId).Show($toast)
    } catch {}
}

# ---------------------------------------------------------------------------
# 4. Classification honnête des formats
# ---------------------------------------------------------------------------
function Get-CodecName {
    param([string]$Ac, [string]$Ext)
    $a = "$Ac".ToLowerInvariant()
    if ($a -in @('', 'none', 'unknown', 'null')) { $a = "$Ext".ToLowerInvariant() }
    switch -Regex ($a) {
        '^opus' { return 'opus' }
        '^mp4a\.6[b9]' { return 'mp3' }
        '^mp3|^mpga|^mp2' { return 'mp3' }
        '^mp4a|^aac|^m4a' { return 'aac' }
        '^vorbis|^ogg|^oga' { return 'vorbis' }
        '^flac' { return 'flac' }
        '^alac' { return 'alac' }
        '^pcm|^wav|^aiff?$|^aif|^wavpack|^wv$|^ape' { return 'pcm' }
        '^ec-3|^eac3|^e-ac-3|^ec3' { return 'eac3' }
        '^ac-3|^ac3' { return 'ac3' }
        '^ac-4' { return 'ac4' }
        '^truehd|^mlp|^thd' { return 'truehd' }
        '^dts' { return 'dts' }
        '^mhm|^mpegh' { return 'mpegh' }
        default { return $a }
    }
}

function Get-ChannelLabel {
    param([int]$N)
    switch ($N) {
        1 { return 'mono' }
        2 { return 'stéréo' }
        4 { return '4 canaux' }
        6 { return '5.1' }
        8 { return '7.1' }
        default { return "$N canaux" }
    }
}

function Get-CodecPretty {
    param([string]$Codec, [string]$Ext)
    switch ($Codec) {
        'opus' { return 'Opus' }
        'aac' { return 'AAC' }
        'vorbis' { return 'Vorbis' }
        'mp3' { return 'MP3' }
        'flac' { return 'FLAC' }
        'alac' { return 'ALAC' }
        'pcm' { return 'PCM/WAV' }
        'eac3' { return 'E-AC-3' }
        'ac3' { return 'AC-3' }
        'ac4' { return 'AC-4' }
        'truehd' { return 'TrueHD' }
        'dts' { return 'DTS' }
        'mpegh' { return 'MPEG-H 3D Audio' }
        default { if ($Codec) { return $Codec.ToUpperInvariant() } else { return "$Ext".ToUpperInvariant() } }
    }
}

# Évalue UN flux audio d'après ce que yt-dlp expose (acodec, canaux, débit, fréquence)
function Get-FormatClass {
    param($F)
    $ext = "$(Get-Val $F 'ext' '')".ToLowerInvariant()
    $codec = Get-CodecName "$(Get-Val $F 'acodec' '')" $ext
    $chRaw = Get-Val $F 'audio_channels' $null
    $known = ($null -ne $chRaw)
    $ch = 2
    if ($known) { $ch = [int]$chRaw }
    $abr = [double](Get-Val $F 'abr' 0)
    if ($abr -le 0) { $abr = [double](Get-Val $F 'tbr' 0) }
    $asr = [double](Get-Val $F 'asr' 0)
    $note = "$(Get-Val $F 'format_note' '')"
    $lossless = ($codec -in @('flac', 'alac', 'pcm'))

    $spatial = 0
    $hint = ''
    if ($codec -in @('eac3', 'ac4', 'truehd') -and $ch -ge 6) { $spatial = 9; $hint = 'Atmos possible, à confirmer après téléchargement' }
    elseif ($codec -eq 'mpegh') { $spatial = 8; $hint = 'base de 360 Reality Audio, à confirmer' }
    elseif ($codec -eq 'dts') { $spatial = 7; $hint = 'DTS:X non confirmé' }
    elseif ($ch -gt 2) { $spatial = 6; $hint = 'surround réel, sans étiquette Atmos/360/DTS:X' }

    $quality = 1
    $qscore = 0.0
    if ($lossless) {
        if ($asr -gt 48000) { $quality = 4 } else { $quality = 3 }
        $qscore = $asr / 1000
    } elseif ($codec -eq 'mp3') {
        $quality = 1
        $qscore = $abr - 30
    } else {
        if ($abr -le 0 -or $abr -ge 96) { $quality = 2 } else { $quality = 1 }
        $bonus = 0
        if ($codec -eq 'opus') { $bonus = 10 } elseif ($codec -eq 'vorbis') { $bonus = -5 }
        $qscore = $abr + $bonus
    }

    $parts = New-Object System.Collections.ArrayList
    [void]$parts.Add((Get-CodecPretty $codec $ext))
    if ($known) { [void]$parts.Add((Get-ChannelLabel $ch)) }
    if ($lossless -and $asr -gt 0) { [void]$parts.Add(('{0:0.#} kHz' -f ($asr / 1000))) }
    if (-not $lossless -and $abr -gt 0) { [void]$parts.Add(('{0:0} kbps' -f $abr)) }
    $label = ($parts -join ' · ')
    if ($note -match 'Original') { $label += ' · fichier original' }
    if ($hint) { $label += ' — ' + $hint }

    $size = [double](Get-Val $F 'filesize' (Get-Val $F 'filesize_approx' 0))
    return [pscustomobject]@{
        FormatId = "$(Get-Val $F 'format_id' '')"; Ext = $ext; Codec = $codec; Channels = $ch; ChanKnown = $known
        Abr = $abr; Asr = $asr; Spatial = $spatial; Quality = $quality; QScore = $qscore
        Lossless = $lossless; Label = $label; Size = $size; Original = ($note -match 'Original')
    }
}

# Mentions dans le titre/la description : ce sont des DÉCLARATIONS, jamais des preuves
function Get-DeclaredTags {
    param([string]$Text)
    $t = ("$Text").ToLowerInvariant()
    $claims = New-Object System.Collections.ArrayList   # Atmos / 360RA / DTS:X : doivent être confirmés par le flux
    $decl = New-Object System.Collections.ArrayList     # 8D / binaural / spatial : effet déclaré sur flux stéréo
    $flags = New-Object System.Collections.ArrayList    # nature de la version
    if ($t -match 'dolby\s*atmos|\batmos\b') { [void]$claims.Add('Dolby Atmos') }
    if ($t -match '360\s*reality\s*audio|\b360\s*ra\b|360ra') { [void]$claims.Add('360 Reality Audio') }
    if ($t -match 'dts[:\s\-]?x\b') { [void]$claims.Add('DTS:X') }
    if ($t -match 'binaural|\b(8|9|16)d\b|\b(8|9|16)d\s*audio') { [void]$decl.Add('8D/binaural') }
    if ($t -match 'spatial\s*audio|3d\s*audio|audio\s*spatial') { [void]$decl.Add('audio 3D/spatial') }
    foreach ($f in @('live', 'cover', 'karaoke', 'instrumental', 'remix', 'sped up', 'slowed', 'nightcore', 'reverb', 'mashup', 'acapella', 'loop', 'reaction')) {
        if ($t -match ('\b' + [regex]::Escape($f) + '\b')) { [void]$flags.Add($f) }
    }
    if ($t -match 'remaster') { [void]$flags.Add('remaster') }
    return [pscustomobject]@{ Claims = @($claims); Declared = @($decl); Flags = @($flags) }
}

# Artiste / titre / album / n° de piste à partir des métadonnées yt-dlp
function Get-Meta {
    param($Info, $Cand)
    $titleRaw = "$(Get-Val $Info 'title' (Get-Val $Cand 'Title' ''))"
    $upl = "$(Get-Val $Info 'uploader' (Get-Val $Info 'channel' (Get-Val $Cand 'Uploader' '')))"
    $artist = ''
    $arts = @(Get-Val $Info 'artists' @())
    if ($arts.Count -gt 0 -and $arts[0]) { $artist = "$($arts[0])" }
    if (-not $artist) { $artist = "$(Get-Val $Info 'artist' (Get-Val $Info 'creator' ''))" }
    $track = "$(Get-Val $Info 'track' '')"
    if (-not $artist -and $upl -match '\s-\sTopic$') { $artist = ($upl -replace '\s-\sTopic$', '') }
    $title = $titleRaw
    if ($track) { $title = $track }
    elseif ($titleRaw -match '^\s*(.+?)\s+[-–—]\s+(.+)$') {
        $left = $Matches[1]; $right = $Matches[2]
        if (-not $artist) { $artist = $left; $title = $right }
        elseif ((Get-PlainKey $left) -eq (Get-PlainKey $artist)) { $title = $right }
    }
    if (-not $artist) { $artist = $upl }
    if (-not $artist) { $artist = 'Artiste inconnu' }
    $title = $title -replace '(?i)\s*[\(\[]\s*(official\s*(music\s*)?(video|audio|lyric\s*video|visuali[sz]er)|lyrics?(\s*video)?|audio(\s*only)?|video\s*clip|hd|hq|4k|visuali[sz]er)\s*[\)\]]', ''
    $title = $title.Trim()
    if (-not $title) { $title = 'Sans titre' }
    $album = "$(Get-Val $Info 'album' '')"
    if (-not $album) { $album = 'Singles' }
    $tn = Get-Val $Info 'track_number' $null
    $no = 0
    if ($null -ne $tn) { $no = [int]$tn }
    return [pscustomobject]@{ Artist = $artist; Title = $title; Album = $album; TrackNo = $no; Year = "$(Get-Val $Info 'release_year' '')" }
}

# ---------------------------------------------------------------------------
# 5. Recherche, analyse, sélection
# ---------------------------------------------------------------------------
function Get-SourceName {
    param([string]$Key)
    $k = "$Key".ToLowerInvariant()
    if ($k -match 'youtube') { return 'YouTube' }
    if ($k -match 'soundcloud') { return 'SoundCloud' }
    if ($k -match '^https?://') { return 'Lien direct' }
    if ($k) { return (Cut $Key 10) }
    return '?'
}

function Find-Candidates {
    param([string]$Query, [string]$Mode)
    $n = [int]$script:Set.Candidates
    $specs = New-Object System.Collections.ArrayList
    [void]$specs.Add(@{ Src = 'YouTube'; Spec = ('ytsearch{0}:{1}' -f ($n + 3), $Query) })
    if ($Mode -eq 'Immersion') {
        [void]$specs.Add(@{ Src = 'YouTube'; Spec = ('ytsearch3:{0} Dolby Atmos spatial audio' -f $Query) })
        if ($script:Set.Include8D) { [void]$specs.Add(@{ Src = 'YouTube'; Spec = ('ytsearch3:{0} 8D audio binaural' -f $Query) }) }
    }
    if ($script:Set.SoundCloud) { [void]$specs.Add(@{ Src = 'SoundCloud'; Spec = ('scsearch{0}:{1}' -f $n, $Query) }) }
    $sets = New-Object System.Collections.ArrayList
    foreach ($s in $specs) { [void]$sets.Add([string[]]((Get-YtBaseArgs) + @('--flat-playlist', '--dump-single-json', $s.Spec))) }
    $res = @(Invoke-ToolPool $script:YTDLP $sets.ToArray() 3 90 { param($d, $t) Write-Step ("  Recherche {0}/{1}" -f $d, $t) })
    Write-Step ''
    $all = New-Object System.Collections.ArrayList
    $idx = 0
    for ($i = 0; $i -lt $specs.Count; $i++) {
        $r = $res[$i]
        if ($r.Code -ne 0) { Write-Log ("recherche échouée [{0}] : {1}" -f $specs[$i].Spec, $r.Err); continue }
        $j = ConvertFrom-JsonLarge $r.Out
        foreach ($e in @(Get-Val $j 'entries' @())) {
            if ($null -eq $e) { continue }
            $url = "$(Get-Val $e 'url' (Get-Val $e 'webpage_url' ''))"
            if (-not $url) { continue }
            [void]$all.Add([pscustomobject]@{
                    Url = $url; Title = "$(Get-Val $e 'title' '')"; Uploader = "$(Get-Val $e 'channel' (Get-Val $e 'uploader' ''))"
                    Duration = [double](Get-Val $e 'duration' 0); Source = $specs[$i].Src; Idx = $idx; Rel = 1.0; Desc = ''
                })
            $idx++
        }
    }
    return @(Select-Candidates $all.ToArray() $Query ($n + $(if ($Mode -eq 'Immersion') { 3 } else { 0 })))
}

# Pertinence, exclusion des versions non voulues (live, cover, karaoké…), dédoublonnage
function Select-Candidates {
    param([object[]]$Cands, [string]$Query, [int]$Max)
    $qTokens = @((Get-PlainKey $Query) -split ' ' | Where-Object { $_.Length -ge 2 })
    $qFlags = @((Get-DeclaredTags $Query).Flags)
    $kept = New-Object System.Collections.ArrayList
    foreach ($c in $Cands) {
        $hay = Get-PlainKey ("$($c.Title) $($c.Uploader)")
        $hit = 0
        foreach ($t in $qTokens) { if ($hay.Contains($t)) { $hit++ } }
        $rel = 1.0
        if ($qTokens.Count -gt 0) { $rel = $hit / $qTokens.Count }
        if ($c.Uploader -match '(?i)\s-\sTopic$') { $rel += 0.15 }
        if ($c.Title -match '(?i)official\s*audio') { $rel += 0.05 }
        $c.Rel = $rel
        $tags = Get-DeclaredTags $c.Title
        $bad = @($tags.Flags | Where-Object { $_ -ne 'remaster' -and $qFlags -notcontains $_ })
        if ($rel -lt 0.6) { continue }
        if ($bad.Count -gt 0) { continue }
        if ($c.Duration -gt 0 -and ($c.Duration -lt 20 -or ($c.Duration -gt 900 -and $Query -notmatch '(?i)mix|album|full'))) { continue }
        [void]$kept.Add($c)
    }
    if ($kept.Count -eq 0) { foreach ($c in ($Cands | Select-Object -First 3)) { [void]$kept.Add($c) } }
    $sorted = @($kept | Sort-Object -Property @{ Expression = { $_.Rel }; Descending = $true }, @{ Expression = { $_.Idx } })
    $seen = @{}
    $out = New-Object System.Collections.ArrayList
    foreach ($c in $sorted) {
        $tg = Get-DeclaredTags $c.Title
        $key = (Get-NormKey $c.Title) + '|' + ((@($tg.Claims) + @($tg.Declared)) -join ',') + '|' + [Math]::Round($c.Duration / 2)
        if ($seen.ContainsKey($key)) { continue }
        $seen[$key] = $true
        [void]$out.Add($c)
        if ($out.Count -ge $Max) { break }
    }
    return $out.ToArray()
}

# Construit une « version » : tous les flux audio réels + déclarations + métadonnées
function New-Version {
    param($Info, $Cand)
    $formats = @(Get-Val $Info 'formats' @())
    $cls = New-Object System.Collections.ArrayList
    foreach ($pass in 1, 2) {
        foreach ($f in $formats) {
            $ac = "$(Get-Val $f 'acodec' '')"
            $vc = "$(Get-Val $f 'vcodec' '')"
            $ext = "$(Get-Val $f 'ext' '')"
            $hasAudio = (($ac -notin @('none', '')) -or ($vc -in @('none', '') -and $ext -in @('wav', 'flac', 'mp3', 'm4a', 'opus', 'ogg', 'aif', 'aiff', 'aac', 'alac')))
            if (-not $hasAudio) { continue }
            if ($pass -eq 1 -and $vc -notin @('none', '')) { continue }
            if ($pass -eq 2 -and ($cls.Count -gt 0)) { continue }
            $fid = "$(Get-Val $f 'format_id' '')"
            $note = "$(Get-Val $f 'format_note' '')"
            if ($fid -match '-drc$' -or $note -match 'DRC') { continue }
            [void]$cls.Add((Get-FormatClass $f))
        }
    }
    if ($cls.Count -eq 0) { return $null }
    $title = "$(Get-Val $Info 'title' (Get-Val $Cand 'Title' ''))"
    $desc = "$(Get-Val $Info 'description' '')"
    if ($desc.Length -gt 400) { $desc = $desc.Substring(0, 400) }
    $tags = Get-DeclaredTags ($title + ' ' + $desc)
    $meta = Get-Meta $Info $Cand
    $lic = "$(Get-Val $Info 'license' '')"
    return [pscustomobject]@{
        Url = "$(Get-Val $Info 'webpage_url' (Get-Val $Cand 'Url' ''))"; Source = (Get-SourceName "$(Get-Val $Info 'extractor_key' (Get-Val $Cand 'Source' ''))")
        Title = $title; Uploader = "$(Get-Val $Info 'uploader' (Get-Val $Cand 'Uploader' ''))"; Duration = [double](Get-Val $Info 'duration' 0)
        Meta = $meta; Formats = $cls.ToArray(); Claims = @($tags.Claims); Declared = @($tags.Declared); Flags = @($tags.Flags)
        DeclSpatial = (@($tags.Declared).Count -gt 0); License = $lic; Rel = [double](Get-Val $Cand 'Rel' 1.0)
        Fmt = $null; Spatial = 0; Altered = $false; Eligible = $true; Score = 0.0; Remark = ''; InLibrary = $null
    }
}

function Get-Versions {
    param([object[]]$Cands)
    $sets = New-Object System.Collections.ArrayList
    foreach ($c in $Cands) { [void]$sets.Add([string[]]((Get-YtBaseArgs) + @('--skip-download', '--dump-single-json', [string]$c.Url))) }
    $res = @(Invoke-ToolPool $script:YTDLP $sets.ToArray() 3 120 { param($d, $t) Write-Step ("  Analyse des flux {0}/{1}" -f $d, $t) })
    Write-Step ''
    $out = New-Object System.Collections.ArrayList
    for ($i = 0; $i -lt $Cands.Count; $i++) {
        $r = $res[$i]
        if ($r.Code -ne 0 -or -not $r.Out) { Write-Log ("analyse échouée [{0}] : {1}" -f $Cands[$i].Url, $r.Err); continue }
        $info = ConvertFrom-JsonLarge $r.Out
        if ($null -eq $info) { continue }
        $v = New-Version $info $Cands[$i]
        if ($null -ne $v) { [void]$out.Add($v) }
    }
    return $out.ToArray()
}

function Get-Remark {
    param($V)
    $r = New-Object System.Collections.ArrayList
    $sp = [int]$V.Fmt.Spatial
    if ($sp -ge 6) { [void]$r.Add('flux multicanal réel') }
    if ($V.Altered) { [void]$r.Add(("{0} déclaré : stéréo traité, non vérifiable" -f ($V.Declared -join '/'))) }
    foreach ($c in $V.Claims) {
        if (($c -eq 'Dolby Atmos' -and $V.Fmt.Spatial -ne 9) -or ($c -eq '360 Reality Audio' -and $V.Fmt.Spatial -ne 8) -or ($c -eq 'DTS:X' -and $V.Fmt.Spatial -ne 7)) {
            [void]$r.Add(("mention « {0} » NON confirmée par le flux" -f $c))
        }
    }
    if ($V.Flags -contains 'remaster') { [void]$r.Add('remaster') }
    if ($V.Fmt.Original) { [void]$r.Add('fichier original fourni par l''artiste') }
    if ($V.License) { [void]$r.Add(("licence : {0}" -f (Cut $V.License 30))) }
    if ($V.InLibrary) { [void]$r.Add('déjà dans la bibliothèque') }
    return ($r -join ' · ')
}

# Choisit le meilleur flux de la version selon le mode et calcule son score
function Resolve-Version {
    param($V, [string]$Mode)
    $fm = @($V.Formats)
    if ($fm.Count -eq 0) { $V.Fmt = $null; $V.Eligible = $false; $V.Score = -1.0; return }
    if ($Mode -eq 'Immersion') {
        $sorted = @($fm | Sort-Object -Property @{ Expression = { $_.Spatial }; Descending = $true }, @{ Expression = { $_.Quality }; Descending = $true }, @{ Expression = { $_.QScore }; Descending = $true })
    } else {
        $stereo = @($fm | Where-Object { $_.Channels -le 2 })
        if ($stereo.Count -gt 0) { $fm = $stereo }
        $sorted = @($fm | Sort-Object -Property @{ Expression = { $_.Quality }; Descending = $true }, @{ Expression = { $_.QScore }; Descending = $true })
    }
    $V.Fmt = $sorted[0]
    $V.Altered = ($V.DeclSpatial -and [int]$V.Fmt.Spatial -lt 6)
    $decl = 0
    if ($V.Altered -and $script:Set.Include8D) { $decl = 5 }
    $V.Eligible = $true
    if ($Mode -ne 'Manuel' -and $V.Altered -and ((-not $script:Set.Include8D) -or $Mode -in @('Lossless', 'HauteQualite'))) { $V.Eligible = $false }
    if ($Mode -eq 'Immersion') {
        $V.Spatial = [Math]::Max([int]$V.Fmt.Spatial, $decl)
        $V.Score = [double]$V.Spatial * 1e6 + [double]$V.Fmt.Quality * 1e4 + [double]$V.Fmt.QScore * 10 + [double]$V.Rel
    } else {
        $V.Spatial = 0
        $V.Score = [double]$V.Fmt.Quality * 1e4 + [double]$V.Fmt.QScore * 10 + [double]$V.Rel
    }
    $V.Remark = Get-Remark $V
}

function Select-BestVersions {
    param([object[]]$Vers, [string]$Mode)
    foreach ($v in $Vers) { Resolve-Version $v $Mode }
    $ok = @($Vers | Where-Object { $_.Eligible })
    if ($ok.Count -eq 0) { $ok = @($Vers | Where-Object { $null -ne $_.Fmt }) }
    # dédoublonnage des versions identiques : on garde la meilleure
    $seen = @{}
    $uniq = New-Object System.Collections.ArrayList
    foreach ($v in @($ok | Sort-Object -Property @{ Expression = { $_.Score }; Descending = $true })) {
        $k = (Get-NormKey $v.Title) + '|' + (@($v.Declared) -join ',') + '|' + [Math]::Round($v.Duration / 2)
        if ($seen.ContainsKey($k)) { continue }
        $seen[$k] = $true
        [void]$uniq.Add($v)
    }
    return $uniq.ToArray()
}

function Get-Reason {
    param($Best, [int]$Total, [string]$Mode)
    $f = $Best.Fmt
    $n = "parmi $Total version(s) analysée(s)"
    switch ($Mode) {
        'Immersion' {
            if ([int]$f.Spatial -ge 6) { return ("Flux spatial/multicanal réel détecté ({0}), prioritaire en mode Immersion. Confirmation définitive par FFprobe après téléchargement." -f $f.Label) }
            if ($Best.Altered) { return ("Aucun flux spatial natif (Atmos, 360RA, DTS:X, multicanal) {0}. Retenu : version « {1} » déclarée par l'uploader, stéréo traité et non vérifiable." -f $n, ($Best.Declared -join '/')) }
            if ([int]$f.Quality -ge 3) { return ("Aucune version spatiale réelle {0}. Meilleure version disponible : flux sans perte ({1})." -f $n, $f.Label) }
            return ("Aucune version spatiale ni sans perte réelle {0}. Meilleure version disponible : {1}, conservé tel quel (sans réencodage)." -f $n, $f.Label)
        }
        'Lossless' {
            if ([int]$f.Quality -ge 3) { return ("Flux sans perte réel {0} : {1}." -f $n, $f.Label) }
            return ("Aucun flux sans perte réel {0}. Meilleure version disponible : {1}. Aucune conversion factice en FLAC n'est faite." -f $n, $f.Label)
        }
        default { return ("Meilleur flux natif {0} : {1}, sans réencodage." -f $n, $f.Label) }
    }
}

# ---------------------------------------------------------------------------
# 6. Téléchargement, vérification, rangement
# ---------------------------------------------------------------------------
function Get-FriendlyError {
    param([string]$Err)
    $e = "$Err"
    if ($e -match 'Sign in to confirm you|not a bot') { return "YouTube demande une vérification anti-robot. Relancez le .bat (mise à jour de yt-dlp) puis réessayez plus tard." }
    if ($e -match 'confirm your age|age-restricted|age restricted') { return "Contenu soumis à une restriction d'âge (connexion requise) : non téléchargeable, aucun contournement n'est tenté." }
    if ($e -match 'Private video|members-only|Join this channel|requires? (a )?login|account') { return "Contenu privé ou réservé aux abonnés : non téléchargeable, aucun contournement n'est tenté." }
    if ($e -match 'not available in your country|geo.?restrict|blocked it in your country') { return "Contenu indisponible dans votre pays." }
    if ($e -match 'Video unavailable|has been removed|is not available|unavailable') { return "Contenu indisponible ou supprimé." }
    if ($e -match 'HTTP Error 429|Too Many Requests') { return "Trop de requêtes : patientez quelques minutes." }
    if ($e -match 'HTTP Error 403|Forbidden') { return "Accès refusé par le serveur (403). Mettez yt-dlp à jour puis réessayez." }
    if ($e -match 'Requested format is not available') { return "Le format choisi n'est plus proposé par la source." }
    if ($e -match 'ffmpeg|ffprobe') { return "FFmpeg/FFprobe introuvable ou en erreur." }
    if ($e -match 'getaddrinfo|timed out|Connection|Temporary failure|Network') { return "Problème réseau : vérifiez votre connexion." }
    $last = @($e -split "`r?`n" | Where-Object { $_ -match '^ERROR' } | Select-Object -Last 1)
    if ($last.Count -gt 0 -and $last[0]) { return (Cut ($last[0] -replace '^ERROR:\s*', '') 160) }
    return 'Échec du téléchargement (voir le journal dans le dossier Logs).'
}

function Write-Step {
    param([string]$Msg)
    if (-not (Test-Interactive)) { if ($Msg) { Write-Host $Msg }; return }
    $w = Get-Width
    Write-Host -NoNewline ("`r" + $Msg.PadRight($w - 1)) -ForegroundColor DarkGray
    if (-not $Msg) { Write-Host -NoNewline "`r" }
}

function Write-Bar {
    param([double]$Pct, [string]$Right)
    if ($Pct -lt 0) { $Pct = 0 }
    if ($Pct -gt 100) { $Pct = 100 }
    $bw = 26
    $f = [int][Math]::Floor($Pct / 100 * $bw)
    $w = Get-Width
    Write-Host -NoNewline "`r  "
    Write-Host -NoNewline ('█' * $f) -ForegroundColor Cyan
    Write-Host -NoNewline ('░' * ($bw - $f)) -ForegroundColor DarkGray
    $txt = (' {0,5:N1} %  {1}' -f $Pct, $Right)
    Write-Host -NoNewline $txt.PadRight([Math]::Max(1, $w - $bw - 3))
}

# Ligne de sortie de yt-dlp -> barre de progression ($S : état partagé)
function Update-Progress {
    param([string]$Line, $S)
    if ($Line.StartsWith('@PRG|')) {
        $p = $Line.Split('|')
        if ($p.Count -lt 6) { return }
        $done = ConvertTo-Dbl $p[1]
        $tot = ConvertTo-Dbl $p[2]
        if ($tot -le 0) { $tot = ConvertTo-Dbl $p[3] }
        $spd = ConvertTo-Dbl $p[4]
        $eta = ConvertTo-Dbl $p[5]
        $pct = 0.0
        if ($tot -gt 0) { $pct = [Math]::Min(100.0, $done * 100.0 / $tot) }
        $S.Pct = $pct
        $right = ''
        if ($spd -gt 0) { $right = (Format-Size $spd) + '/s' }
        if ($eta -gt 0) { $right += '   reste ' + (Format-Duration $eta) }
        if (Test-Interactive) {
            if (((Get-Date) - $S.Last).TotalMilliseconds -ge 200 -or $pct -ge 100) { Write-Bar $pct $right; $S.Last = Get-Date; $S.Shown = $true }
        } else {
            $step = [int][Math]::Floor($pct / 25)
            if ($step -gt $S.Step) { Write-Host ("  {0:N0} %" -f $pct); $S.Step = $step }
        }
    } elseif ($Line.StartsWith('@PP|')) {
        if (-not $S.PP) {
            $S.PP = $true
            if ($S.Shown) { Write-Bar 100 ''; Write-Host '' }
            Say '  Finalisation : pochette et métadonnées…' DarkGray
            $S.Shown = $false
        }
    }
}

function Invoke-Download {
    param($V)
    $stage = Join-Path $script:Dir.Tmp ('job_' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $out = [pscustomobject]@{ Ok = $false; File = ''; Error = ''; Stage = $stage }
    try { [void](New-Item -ItemType Directory -Path $stage -Force) } catch { $out.Error = 'Dossier temporaire inaccessible.'; return $out }
    $a = @('--encoding', 'utf-8', '--quiet', '--no-warnings', '--no-playlist', '--no-mtime',
        '--retries', '5', '--fragment-retries', '5', '--socket-timeout', '20',
        '--progress', '--newline',
        '--progress-template', 'download:@PRG|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s',
        '--progress-template', 'postprocess:@PP|%(progress.postprocessor)s',
        '--ffmpeg-location', $script:FfLoc,
        '-x', '--audio-format', 'best',
        '--embed-thumbnail', '--convert-thumbnails', 'jpg', '--embed-metadata', '--windows-filenames',
        '-P', $stage, '-o', '%(id)s.%(ext)s')
    if ($V.Fmt.FormatId) { $a += @('-f', [string]$V.Fmt.FormatId) }
    if ($script:UseDeno) { $a += @('--js-runtimes', 'deno') }
    $a += $script:ExtraYtArgs
    $a += [string]$V.Url
    $st = @{ Pct = 0.0; Last = [DateTime]::MinValue; Shown = $false; PP = $false; Step = 0 }
    $cb = { param($line, $state) Update-Progress $line $state }
    try { $r = Invoke-ToolStream $script:YTDLP ([string[]]$a) $cb $st }
    catch { $out.Error = $_.Exception.Message; return $out }
    if ($st.Shown) { Write-Bar 100 ''; Write-Host '' }
    $media = Get-ChildItem -LiteralPath $stage -File -ErrorAction SilentlyContinue |
        Where-Object { @('.jpg', '.jpeg', '.png', '.webp', '.part', '.ytdl', '.temp', '.json') -notcontains $_.Extension.ToLowerInvariant() } |
        Sort-Object Length -Descending | Select-Object -First 1
    if ($r.Code -ne 0 -or -not $media -or $media.Length -le 0) {
        Write-Log ("téléchargement échoué [{0}] code {1} : {2}" -f $V.Url, $r.Code, $r.Err)
        $out.Error = Get-FriendlyError $r.Err
        return $out
    }
    $out.Ok = $true
    $out.File = $media.FullName
    return $out
}

function Add-TagsFrom {
    param([hashtable]$Into, $Src)
    if ($null -eq $Src) { return }
    if ($Src -is [System.Collections.IDictionary]) {
        foreach ($k in $Src.Keys) { $Into["$k".ToLowerInvariant()] = "$($Src[$k])" }
    } else {
        foreach ($p in $Src.PSObject.Properties) { $Into[$p.Name.ToLowerInvariant()] = "$($p.Value)" }
    }
}

# ffprobe : source de vérité du format réel
function Get-Probe {
    param([string]$Path)
    $r = Invoke-Tool $script:FFPROBE @('-v', 'error', '-show_format', '-show_streams', '-of', 'json', $Path) 60
    if ($r.Code -ne 0) { return $null }
    $j = ConvertFrom-JsonLarge $r.Out
    if ($null -eq $j) { return $null }
    $aud = $null
    $pic = $false
    $tags = @{}
    foreach ($s in @(Get-Val $j 'streams' @())) {
        $ct = "$(Get-Val $s 'codec_type' '')"
        if ($ct -eq 'audio' -and $null -eq $aud) { $aud = $s }
        if ($ct -eq 'video') {
            $d = Get-Val $s 'disposition' $null
            if ([int](Get-Val $d 'attached_pic' 0) -eq 1) { $pic = $true }
        }
        Add-TagsFrom $tags (Get-Val $s 'tags' $null)
    }
    $fmtj = Get-Val $j 'format' $null
    Add-TagsFrom $tags (Get-Val $fmtj 'tags' $null)
    if ($null -eq $aud) { return $null }
    if ($tags.ContainsKey('metadata_block_picture')) { $pic = $true }
    $dur = ConvertTo-Dbl "$(Get-Val $aud 'duration' (Get-Val $fmtj 'duration' 0))"
    if ($dur -le 0) { $dur = ConvertTo-Dbl "$(Get-Val $fmtj 'duration' 0)" }
    $size = ConvertTo-Dbl "$(Get-Val $fmtj 'size' 0)"
    $br = ConvertTo-Dbl "$(Get-Val $aud 'bit_rate' 0)"
    if ($br -le 0) { $br = ConvertTo-Dbl "$(Get-Val $fmtj 'bit_rate' 0)" }
    if ($br -le 0 -and $dur -gt 0 -and $size -gt 0) { $br = $size * 8 / $dur }
    return [pscustomobject]@{
        Codec = "$(Get-Val $aud 'codec_name' '')"; Profile = "$(Get-Val $aud 'profile' '')"; Channels = [int](Get-Val $aud 'channels' 0)
        Rate = [int](ConvertTo-Dbl "$(Get-Val $aud 'sample_rate' 0)"); Bits = [int](ConvertTo-Dbl "$(Get-Val $aud 'bits_per_raw_sample' (Get-Val $aud 'bits_per_sample' 0))")
        BitRate = $br; Duration = $dur; Size = $size; HasCover = $pic; Tags = $tags
    }
}

# Format RÉEL d'après ffprobe (jamais d'après le titre)
function Get-TrueFormat {
    param($P)
    $codec = "$($P.Codec)".ToLowerInvariant()
    $prof = "$($P.Profile)"
    $ch = [int]$P.Channels
    $chl = Get-ChannelLabel $ch
    $khz = [Math]::Round($P.Rate / 1000.0, 1)
    $kbps = 0
    if ($P.BitRate -gt 0) { $kbps = [int][Math]::Round($P.BitRate / 1000.0) }
    $spatial = 0
    $quality = 1
    $label = ''
    $atmos = $false
    if ($codec -in @('eac3', 'truehd') -and $prof -match 'Atmos') { $atmos = $true; $spatial = 9; $quality = 3; $label = ("Dolby Atmos ({0}) · {1}" -f $(if ($codec -eq 'truehd') { 'TrueHD' } else { 'E-AC-3 JOC' }), $chl) }
    elseif ($codec -eq 'dts' -and $prof -match 'DTS:X') { $spatial = 7; $quality = 3; $label = ("DTS:X · {0}" -f $chl) }
    elseif ($codec -match '^mpegh') { $spatial = 8; $quality = 3; $label = ("MPEG-H 3D Audio (format de 360 Reality Audio) · {0}" -f $chl) }
    elseif ($codec -in @('eac3', 'ac3', 'ac4')) { $quality = 2; if ($ch -gt 2) { $spatial = 6 }; $label = ("Dolby Digital {0} · {1} · pas d'Atmos détecté" -f $(if ($codec -eq 'eac3') { 'Plus' } else { '' }), $chl) }
    elseif ($codec -eq 'truehd') { $quality = 3; if ($ch -gt 2) { $spatial = 6 }; $label = ("Dolby TrueHD · {0} · pas d'Atmos détecté" -f $chl) }
    elseif ($codec -eq 'dts') { $quality = 2; if ($ch -gt 2) { $spatial = 6 }; $label = ("DTS ({0}) · {1} · pas de DTS:X détecté" -f $prof, $chl) }
    elseif ($codec -in @('flac', 'alac') -or $codec -like 'pcm*' -or $codec -in @('wavpack', 'ape')) {
        $hi = ($P.Rate -gt 48000 -or $P.Bits -gt 16)
        if ($hi) { $quality = 4 } else { $quality = 3 }
        if ($ch -gt 2) { $spatial = 6 }
        $name = switch -Regex ($codec) { '^flac' { 'FLAC' } '^alac' { 'ALAC' } '^pcm' { 'PCM/WAV' } default { $codec.ToUpperInvariant() } }
        $bits = ''
        if ($P.Bits -gt 0) { $bits = ('{0} bits / ' -f $P.Bits) }
        $label = ("{0}{1} · {2}{3:0.#} kHz · {4}" -f $name, $(if ($hi) { ' Hi-Res' } else { '' }), $bits, $khz, $chl)
    } else {
        if ($codec -eq 'mp3') { $quality = 1 } elseif ($kbps -gt 0 -and $kbps -lt 96) { $quality = 1 } else { $quality = 2 }
        if ($ch -gt 2) { $spatial = 6 }
        $name = Get-CodecPretty $codec ''
        $label = $name + ' · ' + $chl
        if ($kbps -gt 0) { $label += (' · ~{0} kbps' -f $kbps) }
        if ($P.Rate -gt 0) { $label += (' · {0:0.#} kHz' -f $khz) }
    }
    return [pscustomobject]@{ Label = $label; Spatial = $spatial; Quality = $quality; Atmos = $atmos }
}

function Test-Decode {
    param([string]$Path, [double]$Dur)
    $to = [int][Math]::Max(60, [Math]::Min(900, $Dur * 0.6 + 30))
    # -err_detect crccheck : sans lui, FFmpeg ne vérifie pas les CRC FLAC et laisse passer des fichiers corrompus.
    # Les formats sans checksum (WAV/PCM brut) ne peuvent pas être validés au-delà de leur structure.
    $r = Invoke-Tool $script:FFMPEG @('-v', 'error', '-xerror', '-nostdin', '-err_detect', '+crccheck+bitstream+buffer', '-i', $Path, '-vn', '-f', 'null', '-') $to
    $err = ("$($r.Err)").Trim()
    $partial = ($err -match 'Decoder .* not found|Unknown decoder|No decoder|Unsupported codec|not supported')
    return [pscustomobject]@{ Ok = ($r.Code -eq 0 -and -not $err); Partial = $partial; Err = $err; TimedOut = $r.TimedOut }
}

function Move-ToLibrary {
    param([string]$Src, $Meta, [string]$FmtTag)
    $ext = [IO.Path]::GetExtension($Src)
    $artist = ConvertTo-SafeName ("$($Meta.Artist)" -replace '(?i)\s+(feat\.?|ft\.?|featuring)\s.*$', '') 60
    $album = ConvertTo-SafeName $Meta.Album 60
    $dir = Join-Path (Join-Path $script:Dir.Music $artist) $album
    [void](New-Item -ItemType Directory -Path $dir -Force)
    $prefix = ''
    if ([int]$Meta.TrackNo -gt 0) { $prefix = ('{0:00} - ' -f [int]$Meta.TrackNo) }
    $tag = ConvertTo-SafeName $FmtTag 30
    $max = 100
    $target = ''
    for ($try = 0; $try -lt 4; $try++) {
        $base = ConvertTo-SafeName ($prefix + $Meta.Title) $max
        $target = Join-Path $dir ($base + $ext)
        if (Test-Path -LiteralPath $target) { $target = Join-Path $dir ("$base [$tag]$ext") }
        $i = 2
        while (Test-Path -LiteralPath $target) { $target = Join-Path $dir ("$base [$tag] ($i)$ext"); $i++ }
        if ($target.Length -le 240) { break }
        $max = [Math]::Max(20, $max - 30)
    }
    Move-Item -LiteralPath $Src -Destination $target -Force
    return $target
}

function Remove-Stage {
    param([string]$Stage)
    if ($Stage -and (Test-Path -LiteralPath $Stage)) { try { Remove-Item -LiteralPath $Stage -Recurse -Force -ErrorAction Stop } catch {} }
}

# Vérification + rangement + historique pour une version téléchargée
function Complete-Job {
    param($V, $Dl, [string]$Mode)
    $rec = [ordered]@{
        Date = (Get-Date -Format 'yyyy-MM-dd HH:mm'); Key = ''; Artist = $V.Meta.Artist; Title = $V.Meta.Title; Album = $V.Meta.Album; Path = ''
        Format = ''; Spatial = 0; Quality = 0; Source = $V.Source; Url = $V.Url; Mode = $Mode; Status = 'fail'; SizeMB = 0; Note = ''
    }
    $rec.Key = (Get-NormKey $V.Meta.Artist) + '|' + (Get-NormKey $V.Meta.Title) + '|' + (@($V.Declared) -join ',')
    $res = [pscustomobject]@{ Ok = $false; Rec = $null; Probe = $null; Decode = $null; True = $null; Warnings = @(); File = '' }
    $probe = Get-Probe $Dl.File
    if ($null -eq $probe) {
        $rec.Note = 'Fichier illisible par FFprobe.'
        Remove-Stage $Dl.Stage
        $res.Rec = [pscustomobject]$rec
        Add-HistoryLog $rec
        return $res
    }
    $dec = Test-Decode $Dl.File $probe.Duration
    $tf = Get-TrueFormat $probe
    $warn = New-Object System.Collections.ArrayList
    if (-not $dec.Ok -and -not $dec.Partial) {
        $rec.Note = 'Intégrité : fichier corrompu (' + (Cut (($dec.Err -replace '\[[^\]]*@ 0x[0-9a-fA-F]+\]\s*', '') -replace '\s+', ' ') 100) + ')'
        Remove-Stage $Dl.Stage
        $res.Rec = [pscustomobject]$rec; $res.Probe = $probe; $res.Decode = $dec; $res.True = $tf
        Add-HistoryLog $rec
        return $res
    }
    if ($dec.Partial) { [void]$warn.Add('flux non décodable par FFmpeg : intégrité vérifiée seulement au niveau du conteneur') }
    if ($V.Duration -gt 0 -and $probe.Duration -gt 0 -and [Math]::Abs($V.Duration - $probe.Duration) -gt [Math]::Max(3, $V.Duration * 0.03)) {
        [void]$warn.Add(('durée inattendue : {0} annoncée, {1} obtenue' -f (Format-Duration $V.Duration), (Format-Duration $probe.Duration)))
    }
    $claimed = ($V.Claims | Where-Object { $_ -eq 'Dolby Atmos' }) -and -not $tf.Atmos
    if ($claimed) { [void]$warn.Add('la mention « Dolby Atmos » du titre n''est PAS confirmée : ce fichier n''est pas de l''Atmos') }
    $fmtTag = ($tf.Label -split ' · ')[0]
    $final = Move-ToLibrary $Dl.File $V.Meta $fmtTag
    Remove-Stage $Dl.Stage
    $rec.Path = $final
    $rec.Format = $tf.Label
    $rec.Spatial = $tf.Spatial
    $rec.Quality = $tf.Quality
    $rec.Status = 'ok'
    $rec.SizeMB = [Math]::Round($probe.Size / 1MB, 1)
    $rec.Note = ($warn -join ' ; ')
    Add-HistoryLog $rec
    $res.Ok = $true; $res.Rec = [pscustomobject]$rec; $res.Probe = $probe; $res.Decode = $dec; $res.True = $tf; $res.Warnings = $warn.ToArray(); $res.File = $final
    return $res
}

# ---------------------------------------------------------------------------
# 7. Interface console
# ---------------------------------------------------------------------------
function Show-Header {
    param([string]$Sub = '')
    if (Test-Interactive) { try { Clear-Host } catch {} }
    $w = Get-Width
    $inner = $w - 4
    $count = @(Read-HistoryLog | Where-Object { "$($_.Status)" -eq 'ok' }).Count
    $mode = $script:ModeNames["$($script:Set.Mode)"]
    Say ('  ┌' + ('─' * ($w - 2)) + '┐') DarkCyan
    Say ('  │ ' + ('♪  TÉLÉCHARGEUR MUSICAL  ·  IMMERSION AUDIO' + $(if ($Sub) { '  ›  ' + $Sub } else { '' })).PadRight($inner) + ' │') Cyan
    Say ('  │ ' + ("Mode : {0}   ·   Bibliothèque : {1} titre(s)" -f $mode, $count).PadRight($inner) + ' │') DarkGray
    Say ('  └' + ('─' * ($w - 2)) + '┘') DarkCyan
    Say ''
}

function Wait-Key {
    param([string]$Msg = '  Appuyez sur une touche pour continuer…')
    Say $Msg DarkGray
    if (Test-Interactive) { [void][Console]::ReadKey($true) } else { [void](Read-Host) }
}

# Menu à flèches (↑ ↓, Entrée, Échap, chiffres) ; renvoie l'index ou -1
function Select-Menu {
    param([string[]]$Items, [int]$Default = 0, [string]$Footer = '')
    if (-not (Test-Interactive)) {
        for ($i = 0; $i -lt $Items.Count; $i++) { Say ('   [{0}] {1}' -f ($i + 1), $Items[$i]) }
        $r = Read-Host '   Choix (numéro, vide = annuler)'
        $n = 0
        if ([int]::TryParse("$r", [ref]$n) -and $n -ge 1 -and $n -le $Items.Count) { return ($n - 1) }
        return -1
    }
    $idx = $Default
    $w = Get-Width
    $top = -1
    $lines = $Items.Count + $(if ($Footer) { 1 } else { 0 })
    try { [Console]::CursorVisible = $false } catch {}
    try {
        while ($true) {
            if ($top -ge 0) { [Console]::SetCursorPosition(0, $top) }
            for ($i = 0; $i -lt $Items.Count; $i++) {
                $txt = ('   {0,-2} {1}' -f ($i + 1), $Items[$i])
                $txt = (Cut $txt ($w - 2)).PadRight($w - 1)
                if ($i -eq $idx) { Write-Host (' ▶' + $txt.Substring(1)) -ForegroundColor Black -BackgroundColor Cyan }
                else { Write-Host $txt -ForegroundColor Gray }
            }
            if ($Footer) { Write-Host (Cut $Footer ($w - 1)).PadRight($w - 1) -ForegroundColor DarkGray }
            if ($top -lt 0) { $top = [Math]::Max(0, [Console]::CursorTop - $lines) }
            $k = [Console]::ReadKey($true)
            switch ($k.Key) {
                'UpArrow' { $idx = ($idx - 1 + $Items.Count) % $Items.Count }
                'DownArrow' { $idx = ($idx + 1) % $Items.Count }
                'Home' { $idx = 0 }
                'End' { $idx = $Items.Count - 1 }
                'Enter' { return $idx }
                'Escape' { return -1 }
                default {
                    $d = -1
                    if ($k.KeyChar -ge '1' -and $k.KeyChar -le '9') { $d = [int]([string]$k.KeyChar) - 1 }
                    if ($d -ge 0 -and $d -lt $Items.Count) { return $d }
                }
            }
        }
    } finally { try { [Console]::CursorVisible = $true } catch {} }
}

function Read-Decision {
    Say '  Entrée : télécharger   ·   M : choisir une autre version   ·   Échap : annuler' DarkGray
    if (-not (Test-Interactive)) {
        $r = Read-Host '  [Entrée / m / q]'
        if ("$r" -match '^[mM]') { return 'm' }
        if ("$r" -match '^[qQ]') { return 'esc' }
        return 'enter'
    }
    while ($true) {
        $k = [Console]::ReadKey($true)
        if ($k.Key -eq 'Enter') { return 'enter' }
        if ($k.Key -eq 'Escape') { return 'esc' }
        if ("$($k.KeyChar)" -match '^[mM]$') { return 'm' }
    }
}

function Show-Versions {
    param([object[]]$Vers, $Best)
    $w = Get-Width
    $avail = $w - 4 - 3 - 11 - 8
    $wt = [int]($avail * 0.42)
    $wf = $avail - $wt
    Say ('  ' + ('Source'.PadRight(11)) + ' ' + 'Version'.PadRight($wt) + ' ' + 'Format réel du flux'.PadRight($wf) + ' ' + 'Durée'.PadLeft(6)) DarkGray
    $i = 1
    foreach ($v in $Vers) {
        $isBest = ($null -ne $Best -and [object]::ReferenceEquals($v, $Best))
        $col = 'Gray'
        if ($isBest) { $col = 'Cyan' }
        $fc = 'Gray'
        if ([int]$v.Fmt.Spatial -ge 6) { $fc = 'Magenta' } elseif ($v.Altered) { $fc = 'Yellow' } elseif ([int]$v.Fmt.Quality -ge 3) { $fc = 'Green' }
        $mark = ' '
        if ($isBest) { $mark = '►' }
        Say ('{0} {1,-2} ' -f $mark, $i) $col -NoNewline
        Say ((Cut $v.Source 10).PadRight(11) + ' ') DarkGray -NoNewline
        Say ((Cut $v.Title $wt).PadRight($wt) + ' ') $col -NoNewline
        Say ((Cut $v.Fmt.Label $wf).PadRight($wf) + ' ') $fc -NoNewline
        Say (Format-Duration $v.Duration).PadLeft(6) DarkGray
        if ($v.Remark) {
            $rc = 'DarkGray'
            if ($v.Remark -match 'NON confirmée|non vérifiable') { $rc = 'Yellow' }
            Say ('        ↳ ' + (Cut $v.Remark ($w - 12))) $rc
        }
        $i++
    }
}

function Show-Result {
    param($V, $Dl, $Job)
    $r = $Job.Rec
    Say ''
    if (-not $Job.Ok) {
        Say ('  [ERREUR] {0} — {1}' -f $V.Meta.Artist, $V.Meta.Title) Red
        Say ('           {0}' -f $r.Note) Red
        return
    }
    Say ('  [OK] {0} — {1}' -f $V.Meta.Artist, $V.Meta.Title) Green
    Say ('       Format réel (FFprobe) : {0}' -f $Job.True.Label) Cyan
    $integ = 'décodage complet sans erreur'
    if ($Job.Decode.Partial) { $integ = 'conteneur lu, flux non décodable par FFmpeg' }
    Say ('       Intégrité             : {0} · durée {1}' -f $integ, (Format-Duration $Job.Probe.Duration)) Gray
    $t = $Job.Probe.Tags
    $mk = { param($b) if ($b) { '[x]' } else { '[ ]' } }
    $hasArtist = ($t.ContainsKey('artist') -and $t['artist'])
    $hasAlbum = ($t.ContainsKey('album') -and $t['album'])
    $hasTitle = ($t.ContainsKey('title') -and $t['title'])
    $hasTrack = ($t.ContainsKey('track') -and $t['track'])
    Say ('       Métadonnées           : artiste {0}  titre {1}  album {2}  piste {3}  pochette {4}' -f (& $mk $hasArtist), (& $mk $hasTitle), (& $mk $hasAlbum), (& $mk $hasTrack), (& $mk $Job.Probe.HasCover)) Gray
    foreach ($w in $Job.Warnings) { Say ('       [!] {0}' -f $w) Yellow }
    Say ('       Fichier               : {0}' -f $r.Path.Replace($script:Dir.Data + [IO.Path]::DirectorySeparatorChar, '')) DarkGray
}

# Chaîne complète : recherche -> analyse -> sélection -> téléchargement -> vérification
function Invoke-Pipeline {
    param([string]$Query, [string]$Mode, [bool]$Interactive)
    $out = [pscustomobject]@{ Status = 'fail'; Message = ''; Rec = $null }
    $Query = $Query.Trim()
    if ($Query -match '^[A-Za-z][A-Za-z0-9+.\-]*://') {
        $cands = @([pscustomobject]@{ Url = $Query; Title = ''; Uploader = ''; Duration = 0.0; Source = (Get-SourceName $Query); Idx = 0; Rel = 1.0 })
    } else {
        Say ("  Recherche des versions de « {0} »…" -f $Query) Cyan
        $cands = @(Find-Candidates $Query $Mode)
        if ($cands.Count -eq 0) { Say '  [!] Aucun résultat exploitable.' Yellow; $out.Message = 'aucun résultat'; return $out }
    }
    Say ("  Analyse de {0} version(s) : formats audio réellement exposés par la source…" -f $cands.Count) Cyan
    $vers = @(Get-Versions $cands)
    if ($vers.Count -eq 0) { Say '  [!] Aucune version analysable (source indisponible ou protégée).' Yellow; $out.Message = 'aucune version analysable'; return $out }
    foreach ($v in $vers) { $v.InLibrary = Find-InLibrary ((Get-NormKey $v.Meta.Artist) + '|' + (Get-NormKey $v.Meta.Title) + '|' + (@($v.Declared) -join ',')) }
    $ranked = @(Select-BestVersions $vers $Mode)
    if ($ranked.Count -eq 0) { Say '  [!] Aucune version exploitable.' Yellow; $out.Message = 'aucune version exploitable'; return $out }
    $best = $ranked[0]
    Say ''
    Show-Versions $ranked $best
    Say ''
    Say ('  Format retenu : {0}' -f $best.Fmt.Label) Cyan
    Say ('  Raison        : {0}' -f (Get-Reason $best $vers.Count $Mode)) Gray
    if ($best.InLibrary) {
        $lib = $best.InLibrary
        if ([int]$lib.Spatial -ge [int]$best.Fmt.Spatial -and [int]$lib.Quality -ge [int]$best.Fmt.Quality) {
            Say ("  [!] Déjà dans la bibliothèque, format équivalent ou meilleur : {0}" -f $lib.Format) Yellow
            if (-not $Interactive) { $out.Status = 'skip'; $out.Message = 'doublon'; return $out }
        }
    }
    if ($Mode -eq 'Manuel' -or ($Interactive -and $script:Set.Confirm)) {
        while ($true) {
            $d = 'm'
            if ($Mode -ne 'Manuel') { $d = Read-Decision }
            if ($d -eq 'esc') { $out.Status = 'cancel'; return $out }
            if ($d -eq 'enter') { break }
            $items = @($ranked | ForEach-Object { ('{0} · {1} · {2}' -f (Cut $_.Source 10), (Cut $_.Title 38), (Cut $_.Fmt.Label 60)) })
            $i = Select-Menu -Items $items -Footer '  Entrée : choisir · Échap : annuler'
            if ($i -lt 0) { $out.Status = 'cancel'; return $out }
            $best = $ranked[$i]
            Say ('  Version choisie : {0}' -f $best.Fmt.Label) Cyan
            break
        }
    }
    Say ''
    Say ('  ♪ {0} — {1}' -f $best.Meta.Artist, $best.Meta.Title) White
    Say ('    {0}  ·  source : {1}' -f $best.Fmt.Label, $best.Source) DarkGray
    $dl = Invoke-Download $best
    if (-not $dl.Ok) {
        Say ('  [ERREUR] {0}' -f $dl.Error) Red
        Remove-Stage $dl.Stage
        $out.Message = $dl.Error
        Add-HistoryLog ([ordered]@{ Date = (Get-Date -Format 'yyyy-MM-dd HH:mm'); Key = ''; Artist = $best.Meta.Artist; Title = $best.Meta.Title; Album = ''; Path = ''; Format = ''; Spatial = 0; Quality = 0; Source = $best.Source; Url = $best.Url; Mode = $Mode; Status = 'fail'; SizeMB = 0; Note = $dl.Error })
        return $out
    }
    $job = Complete-Job $best $dl $Mode
    Show-Result $best $dl $job
    $out.Rec = $job.Rec
    if ($job.Ok) {
        $out.Status = 'ok'
        if ($Interactive) { Send-Toast 'Téléchargement terminé' ("{0} — {1}`n{2}" -f $best.Meta.Artist, $best.Meta.Title, $job.True.Label) }
    } else { $out.Message = $job.Rec.Note; if ($Interactive) { Send-Toast 'Échec du téléchargement' ("{0} — {1}" -f $best.Meta.Artist, $best.Meta.Title) } }
    return $out
}

function Select-Mode {
    $items = @($script:Modes | ForEach-Object { ('{0,-20} {1}' -f $script:ModeNames[$_], $script:ModeHelp[$_]) })
    $def = [Array]::IndexOf($script:Modes, "$($script:Set.Mode)")
    if ($def -lt 0) { $def = 0 }
    Say '  Mode de qualité :' Cyan
    $i = Select-Menu -Items $items -Default $def -Footer '  ↑ ↓ + Entrée · Échap : annuler'
    if ($i -lt 0) { return $null }
    $script:Set.Mode = $script:Modes[$i]
    Save-Settings
    return $script:Modes[$i]
}

function Expand-Playlist {
    param([string]$Url)
    $a = @('--encoding', 'utf-8', '--no-warnings', '--yes-playlist', '--flat-playlist', '--dump-single-json')
    if ($script:UseDeno) { $a += @('--js-runtimes', 'deno') }
    $a += $Url
    $r = Invoke-Tool $script:YTDLP ([string[]]$a) 120
    $urls = New-Object System.Collections.ArrayList
    if ($r.Code -eq 0) {
        $j = ConvertFrom-JsonLarge $r.Out
        foreach ($e in @(Get-Val $j 'entries' @())) {
            $u = "$(Get-Val $e 'url' (Get-Val $e 'webpage_url' ''))"
            if ($u) { [void]$urls.Add($u) }
        }
    }
    return $urls.ToArray()
}

function Read-Again {
    Say ''
    Say '  Entrée : nouvelle recherche   ·   Échap : retour au menu' DarkGray
    if (-not (Test-Interactive)) { return $false }
    while ($true) {
        $k = [Console]::ReadKey($true)
        if ($k.Key -eq 'Enter') { return $true }
        if ($k.Key -eq 'Escape') { return $false }
    }
}

function Start-SearchFlow {
    while ($true) {
        Show-Header 'Recherche'
        Say '  Titre à rechercher [Artiste - Titre] ou lien http(s)  ·  vide = retour' Gray
        $q = "$(Read-Host '  ♪ Recherche')".Trim().Trim('"')
        if (-not $q) { return }
        $mode = Select-Mode
        if (-not $mode) { continue }
        Say ''
        [void](Invoke-Pipeline $q $mode $true)
        if (-not (Read-Again)) { return }
    }
}

function Start-UrlFlow {
    Show-Header 'Lien direct'
    Say '  Collez un lien http(s) (morceau ou playlist)  ·  vide = retour' Gray
    $u = "$(Read-Host '  Lien')".Trim().Trim('"')
    if (-not $u) { return }
    if ($u -notmatch '^https?://') { Say '  [!] Ce n''est pas un lien. Utilisez « Rechercher un morceau ».' Yellow; Wait-Key; return }
    $mode = Select-Mode
    if (-not $mode) { return }
    $urls = @($u)
    if ($u -match 'list=') {
        $pure = ($u -match '/playlist\?')
        $all = $pure
        if (-not $pure) {
            Say ''
            $i = Select-Menu -Items @('Télécharger uniquement ce morceau', 'Télécharger TOUTE la playlist') -Footer '  Cette URL contient aussi une playlist'
            if ($i -lt 0) { return }
            $all = ($i -eq 1)
        }
        if ($all) {
            Say '  Lecture de la playlist…' Cyan
            $urls = @(Expand-Playlist $u)
            if ($urls.Count -eq 0) { Say '  [!] Playlist vide ou illisible.' Yellow; Wait-Key; return }
            Say ("  {0} morceau(x) trouvé(s)." -f $urls.Count) Gray
        }
    }
    Invoke-Batch $urls $mode
    Wait-Key
}

function Invoke-Batch {
    param([string[]]$Items, [string]$Mode)
    $m = $Mode
    $interactive = $false
    if ($Items.Count -eq 1) { $interactive = $true }
    if ($m -eq 'Manuel' -and $Items.Count -gt 1) { $m = 'Immersion'; Say '  Mode Manuel indisponible en lot : Immersion maximale utilisé.' Yellow }
    $ok = 0; $ko = 0; $skip = 0
    $fails = New-Object System.Collections.ArrayList
    $n = 0
    foreach ($it in $Items) {
        $n++
        Say ''
        Say ('  ── [{0}/{1}] {2}' -f $n, $Items.Count, (Cut $it 80)) DarkCyan
        $r = Invoke-Pipeline $it $m $interactive
        switch ($r.Status) {
            'ok' { $ok++ }
            'skip' { $skip++ }
            'cancel' { $skip++ }
            default { $ko++; [void]$fails.Add(("{0} : {1}" -f (Cut $it 50), $r.Message)) }
        }
    }
    if ($Items.Count -gt 1) {
        Say ''
        Say ('  ═══ Terminé : {0} réussi(s), {1} ignoré(s), {2} en erreur sur {3}.' -f $ok, $skip, $ko, $Items.Count) $(if ($ko -gt 0) { 'Yellow' } else { 'Green' })
        foreach ($f in $fails) { Say ('      - {0}' -f $f) Red }
        Send-Toast 'Lot terminé' ("{0} réussi(s), {1} ignoré(s), {2} en erreur" -f $ok, $skip, $ko)
    }
}

function Read-ListLines {
    if (-not (Test-Path -LiteralPath $script:Liste)) { return @() }
    $o = @(Get-Content -LiteralPath $script:Liste -Encoding UTF8 | ForEach-Object { "$_".Trim().Trim('"') } | Where-Object { $_ -and -not $_.StartsWith('#') })
    return $o
}

function Start-BatchFlow {
    Show-Header 'Lot'
    if (-not (Test-Path -LiteralPath $script:Liste)) { try { [IO.File]::WriteAllText($script:Liste, "# Une URL ou un titre par ligne. Les lignes # sont ignorées.`r`n", $script:UTF8) } catch {} }
    $lines = @(Read-ListLines)
    Say ('  Fichier : {0}' -f $script:Liste) DarkGray
    if ($lines.Count -eq 0) {
        Say '  Aucune entrée active (lignes sans #). Ajoutez des liens ou des titres, une entrée par ligne.' Yellow
        $i = Select-Menu -Items @('Ouvrir le fichier dans le Bloc-notes', 'Retour')
        if ($i -eq 0) { Start-Process notepad.exe -ArgumentList ('"{0}"' -f $script:Liste) }
        return
    }
    Say ('  {0} entrée(s) active(s).' -f $lines.Count) Gray
    $i = Select-Menu -Items @('Lancer le lot', 'Ouvrir le fichier dans le Bloc-notes', 'Retour')
    if ($i -eq 1) { Start-Process notepad.exe -ArgumentList ('"{0}"' -f $script:Liste); return }
    if ($i -ne 0) { return }
    $mode = Select-Mode
    if (-not $mode) { return }
    $all = $false
    if (@($lines | Where-Object { $_ -match '^https?://.*list=' }).Count -gt 0) {
        $j = Select-Menu -Items @('Playlists : télécharger seulement le morceau ciblé', 'Playlists : télécharger TOUTE la playlist') -Footer '  Certaines URL contiennent une playlist'
        if ($j -lt 0) { return }
        $all = ($j -eq 1)
    }
    $items = New-Object System.Collections.ArrayList
    foreach ($l in $lines) {
        if ($l -match '^https?://.*list=' -and ($all -or $l -match '/playlist\?')) {
            foreach ($u in @(Expand-Playlist $l)) { [void]$items.Add($u) }
        } else { [void]$items.Add($l) }
    }
    Invoke-Batch $items.ToArray() $mode
    Wait-Key
}

function Show-HistoryView {
    Show-Header 'Historique'
    $h = @(Read-HistoryLog 25)
    if ($h.Count -eq 0) { Say '  Aucun téléchargement pour le moment.' DarkGray; Wait-Key; return }
    $w = Get-Width
    $wt = [int](($w - 24) * 0.5)
    $wf = $w - 24 - $wt
    foreach ($e in $h) {
        $ok = ("$($e.Status)" -eq 'ok')
        $col = 'Red'
        if ($ok) { $col = 'Green' }
        $st = '[ERR]'
        if ($ok) { $st = '[OK] ' }
        Say ('  {0} {1}  ' -f $e.Date, $st) $col -NoNewline
        Say ((Cut ("{0} — {1}" -f $e.Artist, $e.Title) $wt).PadRight($wt) + ' ') Gray -NoNewline
        $tail = $e.Format
        if (-not $ok) { $tail = $e.Note }
        Say (Cut "$tail" $wf) DarkGray
    }
    Say ''
    Say ('  Journal complet : {0}' -f $script:HistFile) DarkGray
    Wait-Key
}

function Show-Settings {
    while ($true) {
        Show-Header 'Réglages'
        $s = $script:Set
        $onoff = { param($b) if ($b) { 'activé' } else { 'désactivé' } }
        $items = @(
            ('Mode par défaut             : {0}' -f $script:ModeNames["$($s.Mode)"]),
            ('Notifications Windows       : {0}' -f (& $onoff $s.Notify)),
            ('Versions analysées/recherche : {0}' -f $s.Candidates),
            ('Inclure versions 8D/binaural : {0}' -f (& $onoff $s.Include8D)),
            ('Chercher aussi sur SoundCloud : {0}' -f (& $onoff $s.SoundCloud)),
            ('Confirmer avant téléchargement : {0}' -f (& $onoff $s.Confirm)),
            'Retour')
        $i = Select-Menu -Items $items -Footer '  Entrée : modifier · Échap : retour'
        switch ($i) {
            0 { $k = ([Array]::IndexOf($script:Modes, "$($s.Mode)") + 1) % $script:Modes.Count; $s.Mode = $script:Modes[$k] }
            1 { $s.Notify = -not $s.Notify }
            2 { $vals = @(3, 4, 6, 8); $k = ([Array]::IndexOf($vals, [int]$s.Candidates) + 1) % $vals.Count; $s.Candidates = $vals[$k] }
            3 { $s.Include8D = -not $s.Include8D }
            4 { $s.SoundCloud = -not $s.SoundCloud }
            5 { $s.Confirm = -not $s.Confirm }
            default { return }
        }
        Save-Settings
    }
}

function Show-LocalAnalysis {
    Show-Header 'Analyse locale'
    Say '  Analyse du format RÉEL d''un fichier ou d''un dossier (aucune modification).' Gray
    $p = "$(Read-Host '  Chemin (vide = retour)')".Trim().Trim('"')
    if (-not $p) { return }
    if (-not (Test-Path -LiteralPath $p)) { Say '  [!] Chemin introuvable.' Yellow; Wait-Key; return }
    $ext = @('.flac', '.wav', '.aif', '.aiff', '.m4a', '.mp4', '.mp3', '.opus', '.ogg', '.oga', '.aac', '.ac3', '.eac3', '.ec3', '.thd', '.dts', '.mka', '.wv', '.ape', '.caf', '.mlp')
    if (Test-Path -LiteralPath $p -PathType Container) {
        $files = @(Get-ChildItem -LiteralPath $p -Recurse -File | Where-Object { $ext -contains $_.Extension.ToLowerInvariant() } | Select-Object -First 200)
    } else { $files = @(Get-Item -LiteralPath $p) }
    if ($files.Count -eq 0) { Say '  Aucun fichier audio reconnu.' Yellow; Wait-Key; return }
    $w = Get-Width
    $wn = [int](($w - 4) * 0.35)
    foreach ($f in $files) {
        $pr = Get-Probe $f.FullName
        if ($null -eq $pr) { Say ('  [ ? ] {0}  (illisible)' -f (Cut $f.Name $wn)) Red; continue }
        $t = Get-TrueFormat $pr
        $col = 'Gray'
        if ($t.Spatial -ge 6) { $col = 'Magenta' } elseif ($t.Quality -ge 3) { $col = 'Green' }
        Say ('  {0} ' -f (Cut $f.Name $wn).PadRight($wn)) Gray -NoNewline
        Say ((Cut $t.Label ($w - $wn - 6))) $col
    }
    Wait-Key
}

function Initialize-Environment {
    foreach ($d in @($script:Dir.Data, $script:Dir.Music, $script:Dir.Cfg, $script:Dir.Log, $script:Dir.Tmp)) {
        if (-not (Test-Path -LiteralPath $d)) { try { [void](New-Item -ItemType Directory -Path $d -Force) } catch {} }
    }
    # nettoyage des restes de jobs interrompus (> 1 jour)
    try {
        Get-ChildItem -LiteralPath $script:Dir.Tmp -Directory -Filter 'job_*' -ErrorAction SilentlyContinue |
            Where-Object { $_.LastWriteTime -lt (Get-Date).AddDays(-1) } | ForEach-Object { Remove-Item -LiteralPath $_.FullName -Recurse -Force -ErrorAction SilentlyContinue }
    } catch {}
    $script:Set = Get-Settings
}

function Test-Tools {
    $miss = @()
    if (-not (Test-Path -LiteralPath $script:YTDLP)) { $miss += 'yt-dlp' }
    if (-not (Test-Path -LiteralPath $script:FFMPEG)) { $miss += 'ffmpeg' }
    if (-not (Test-Path -LiteralPath $script:FFPROBE)) { $miss += 'ffprobe' }
    return $miss
}

function Start-Main {
    Initialize-Environment
    $miss = @(Test-Tools)
    if ($miss.Count -gt 0) {
        Say ('  [ERREUR] Composants introuvables : {0}. Relancez telechargeur-complet.bat.' -f ($miss -join ', ')) Red
        exit 1
    }
    $last = 0
    while ($true) {
        Show-Header ''
        $items = @(
            'Rechercher et télécharger un morceau',
            'Télécharger depuis un lien (morceau ou playlist)',
            'Télécharger le lot  (liens_a_telecharger.txt)',
            'Historique des téléchargements',
            'Réglages',
            'Analyser le format réel d''un fichier ou dossier local',
            'Ouvrir le dossier Musique',
            'Mode classique  (ancien menu : Audio / Vidéo MP4 / Lot)',
            'Quitter')
        $i = Select-Menu -Items $items -Default $last -Footer '  ↑ ↓ + Entrée  ·  chiffres 1-9  ·  Échap : quitter'
        if ($i -ge 0) { $last = $i }
        switch ($i) {
            0 { Start-SearchFlow }
            1 { Start-UrlFlow }
            2 { Start-BatchFlow }
            3 { Show-HistoryView }
            4 { Show-Settings }
            5 { Show-LocalAnalysis }
            6 { Start-Process explorer.exe -ArgumentList ('"{0}"' -f $script:Dir.Music) }
            7 { exit 10 }
            default { exit 0 }
        }
    }
}

# ---------------------------------------------------------------------------
# 8. Auto-test (sans réseau) : powershell -File Immersion.ps1 -SelfTest
# ---------------------------------------------------------------------------
function Invoke-SelfTest {
    $script:T = @{ Pass = 0; Fail = 0 }
    $chk = {
        param([string]$Name, $Cond)
        if ($Cond) { $script:T.Pass++ } else { $script:T.Fail++; Write-Host ("  ÉCHEC : {0}" -f $Name) -ForegroundColor Red }
    }
    $script:Set = @{ Mode = 'Immersion'; Notify = $false; Candidates = 4; Include8D = $true; SoundCloud = $true; Confirm = $true }

    # -- classification des flux --
    $opus = Get-FormatClass @{ format_id = '251'; acodec = 'opus'; vcodec = 'none'; abr = 130; asr = 48000; audio_channels = 2; ext = 'webm' }
    $m4a = Get-FormatClass @{ format_id = '140'; acodec = 'mp4a.40.2'; vcodec = 'none'; abr = 129; asr = 44100; audio_channels = 2; ext = 'm4a' }
    $flac = Get-FormatClass @{ format_id = 'x'; acodec = 'flac'; vcodec = 'none'; asr = 96000; audio_channels = 2; ext = 'flac' }
    $flac44 = Get-FormatClass @{ format_id = 'x'; acodec = 'flac'; asr = 44100; audio_channels = 2; ext = 'flac' }
    $sc = Get-FormatClass @{ format_id = 'download'; ext = 'wav'; vcodec = 'none'; format_note = 'Original' }
    $ec3 = Get-FormatClass @{ format_id = 'y'; acodec = 'ec-3'; abr = 640; asr = 48000; audio_channels = 6; ext = 'm4a' }
    $s51 = Get-FormatClass @{ format_id = '258'; acodec = 'mp4a.40.2'; abr = 384; asr = 48000; audio_channels = 6; ext = 'm4a' }
    $mp3 = Get-FormatClass @{ format_id = 'm'; acodec = 'mp3'; abr = 320; asr = 44100; audio_channels = 2; ext = 'mp3' }
    & $chk 'opus stéréo = qualité 2, spatial 0' ($opus.Quality -eq 2 -and $opus.Spatial -eq 0 -and $opus.Codec -eq 'opus')
    & $chk 'aac = qualité 2' ($m4a.Quality -eq 2 -and $m4a.Codec -eq 'aac')
    & $chk 'flac 96 kHz = Hi-Res (4)' ($flac.Quality -eq 4)
    & $chk 'flac 44,1 kHz = lossless (3)' ($flac44.Quality -eq 3)
    & $chk 'SoundCloud original WAV (sans acodec) = lossless' ($sc.Quality -eq 3 -and $sc.Original)
    & $chk 'E-AC-3 6 canaux = Atmos POSSIBLE (9), jamais confirmé avant ffprobe' ($ec3.Spatial -eq 9 -and $ec3.Label -match 'à confirmer')
    & $chk 'AAC 5.1 = multicanal (6)' ($s51.Spatial -eq 6 -and $s51.Label -match '5\.1')
    & $chk 'mp3 320 = qualité 1 (dernier recours)' ($mp3.Quality -eq 1)

    # -- déclarations --
    $d1 = Get-DeclaredTags 'Artiste - Titre (8D Audio) use headphones'
    $d2 = Get-DeclaredTags 'Artiste - Titre [Dolby Atmos]'
    $d3 = Get-DeclaredTags 'Artiste - Titre (Live at Wembley)'
    & $chk '8D détecté comme déclaration' ($d1.Declared -contains '8D/binaural')
    & $chk 'Atmos = mention à confirmer, pas une déclaration spatiale' ($d2.Claims -contains 'Dolby Atmos' -and $d2.Declared.Count -eq 0)
    & $chk 'live détecté comme version non voulue' ($d3.Flags -contains 'live')

    # -- dictionnaires génériques (ce que renvoie JavaScriptSerializer sous Windows) --
    $toDict = $null
    $toDict = {
        param($o)
        if ($o -is [System.Collections.IDictionary]) {
            $d = New-Object 'System.Collections.Generic.Dictionary[string,object]'
            foreach ($k in $o.Keys) { $d[[string]$k] = (& $toDict $o[$k]) }
            return $d
        }
        if ($o -is [System.Collections.IEnumerable] -and $o -isnot [string]) { return , @(foreach ($i in $o) { & $toDict $i }) }
        return $o
    }
    $gi = & $toDict @{ title = 'Artiste - Titre'; uploader = 'Artiste'; duration = 200; extractor_key = 'Soundcloud'; webpage_url = 'https://exemple/x'
        formats = @(@{ format_id = 'download'; ext = 'flac'; acodec = 'flac'; vcodec = 'none'; asr = 96000; format_note = 'Original' }, @{ format_id = 'http_mp3'; ext = 'mp3'; acodec = 'mp3'; vcodec = 'none'; abr = 128 }) }
    & $chk 'Dictionary<string,object> : type réellement générique' ($gi.GetType().Name -match 'Dictionary')
    & $chk 'Get-Val lit une clé présente/absente sur Dictionary' ((Get-Val $gi 'title' '') -eq 'Artiste - Titre' -and (Get-Val $gi 'absent' 'defaut') -eq 'defaut')
    $gv = New-Version $gi ([pscustomobject]@{ Title = 't'; Uploader = 'u'; Url = 'u'; Source = 'SoundCloud'; Rel = 1.0 })
    & $chk 'New-Version sur Dictionary : 2 flux, FLAC original détecté' ($null -ne $gv -and @($gv.Formats).Count -eq 2 -and (@($gv.Formats | Where-Object { $_.Original -and $_.Quality -ge 3 }).Count -eq 1))
    $tg = @{}
    Add-TagsFrom $tg (& $toDict @{ ARTIST = 'A'; Title = 'T' })
    & $chk 'Add-TagsFrom sur Dictionary (clés en minuscules)' ($tg['artist'] -eq 'A' -and $tg['title'] -eq 'T')

    # -- sélection selon les modes --
    $mk = {
        param($title, $formats, $rel)
        $info = @{ title = $title; uploader = 'Artiste'; duration = 200; formats = $formats; webpage_url = 'https://exemple/' + [guid]::NewGuid().ToString('N'); extractor_key = 'Youtube' }
        New-Version $info ([pscustomobject]@{ Title = $title; Uploader = 'Artiste'; Url = 'u'; Source = 'YouTube'; Rel = $rel })
    }
    $fOpus = @(@{ format_id = '251'; acodec = 'opus'; vcodec = 'none'; abr = 130; asr = 48000; audio_channels = 2; ext = 'webm' }, @{ format_id = '251-drc'; acodec = 'opus'; vcodec = 'none'; abr = 130; asr = 48000; audio_channels = 2; ext = 'webm'; format_note = 'medium, DRC' })
    $fFlac = @(@{ format_id = 'download'; ext = 'flac'; vcodec = 'none'; acodec = 'flac'; asr = 96000; audio_channels = 2; format_note = 'Original' })
    $f51 = @(@{ format_id = '258'; acodec = 'mp4a.40.2'; vcodec = 'none'; abr = 384; asr = 48000; audio_channels = 6; ext = 'm4a' }, $fOpus[0])
    $vOff = & $mk 'Artiste - Titre (Official Audio)' $fOpus 1.2
    $v8d = & $mk 'Artiste - Titre (8D Audio)' $fOpus 1.0
    $vAtm = & $mk 'Artiste - Titre (Dolby Atmos)' $fOpus 1.0
    $vFl = & $mk 'Artiste - Titre' $fFlac 1.0
    $v51 = & $mk 'Artiste - Titre (Surround)' $f51 1.0
    & $chk 'flux -drc écarté' (@($vOff.Formats).Count -eq 1)
    $all = @($vOff, $v8d, $vAtm, $vFl, $v51)
    $r = @(Select-BestVersions $all 'Immersion')
    & $chk 'Immersion : le flux 5.1 réel passe en premier' ($r[0].Title -match 'Surround')
    $r2 = @(Select-BestVersions @($vOff, $v8d, $vAtm, $vFl) 'Immersion')
    & $chk 'Immersion : sans multicanal, le 8D DÉCLARÉ passe avant le lossless' ($r2[0].Title -match '8D')
    & $chk '8D marqué comme non vérifiable' ($r2[0].Remark -match 'non vérifiable')
    $script:Set.Include8D = $false
    $r3 = @(Select-BestVersions @($vOff, $v8d, $vAtm, $vFl) 'Immersion')
    & $chk 'Immersion sans 8D : le FLAC passe avant l''opus' ($r3[0].Fmt.Quality -eq 4)
    $script:Set.Include8D = $true
    $vAtm2 = & $mk 'Artiste - Titre (Dolby Atmos)' $fOpus 1.0
    Resolve-Version $vAtm2 'Immersion'
    & $chk 'Mention Atmos sur flux stéréo : AUCUN bonus spatial' ($vAtm2.Spatial -eq 0 -and $vAtm2.Remark -match 'NON confirmée')
    $r4 = @(Select-BestVersions $all 'Lossless')
    & $chk 'Lossless : le FLAC passe en premier' ($r4[0].Fmt.Quality -eq 4)
    $r5 = @(Select-BestVersions @($vOff, $v8d, $vAtm) 'HauteQualite')
    & $chk 'Haute qualité : le 8D (altéré) est écarté' (@($r5 | Where-Object { $_.Title -match '8D' }).Count -eq 0)
    & $chk 'Raison explicite quand aucune version spatiale' ((Get-Reason $r5[0] 3 'Immersion') -match 'Aucune version spatiale')

    # -- filtrage des candidats de recherche --
    $mkc = { param($t, $u, $d, $i) [pscustomobject]@{ Url = "https://exemple/$i"; Title = $t; Uploader = $u; Duration = [double]$d; Source = 'YouTube'; Idx = $i; Rel = 1.0; Desc = '' } }
    $cl = @(
        (& $mkc 'Daft Punk - Get Lucky (Official Audio)' 'Daft Punk - Topic' 248 0),
        (& $mkc 'Daft Punk - Get Lucky (Live at Coachella)' 'FestivalTV' 305 1),
        (& $mkc 'Get Lucky - Daft Punk (cover by Marie)' 'Marie' 250 2),
        (& $mkc 'Daft Punk - Get Lucky (Official Audio)' 'AutreChaine' 248 3),
        (& $mkc 'Une chanson sans rapport du tout' 'Inconnu' 200 4),
        (& $mkc 'Daft Punk - Get Lucky (8D Audio)' 'Audio8D' 248 5),
        (& $mkc 'Daft Punk - Get Lucky (1 hour loop)' 'Boucle' 3600 6)
    )
    $sel = @(Select-Candidates $cl 'Daft Punk - Get Lucky' 8)
    & $chk 'candidats : live, cover, boucle 1 h et hors-sujet exclus' (@($sel | Where-Object { $_.Title -match 'Live|cover|loop|sans rapport' }).Count -eq 0)
    & $chk 'candidats : doublon exact réduit à une seule entrée' (@($sel | Where-Object { $_.Title -eq 'Daft Punk - Get Lucky (Official Audio)' }).Count -eq 1)
    & $chk 'candidats : la version 8D reste proposée comme version distincte' (@($sel | Where-Object { $_.Title -match '8D' }).Count -eq 1)
    & $chk 'candidats : la chaîne « - Topic » est préférée au doublon' ($sel[0].Uploader -match 'Topic')
    $selLive = @(Select-Candidates $cl 'Daft Punk - Get Lucky live' 8)
    & $chk 'candidats : « live » demandé explicitement => version live conservée' (@($selLive | Where-Object { $_.Title -match 'Live' }).Count -eq 1)

    # -- noms, clés, quoting --
    & $chk 'nom réservé protégé' ((ConvertTo-SafeName 'CON') -eq '_CON')
    & $chk 'caractères interdits remplacés' ((ConvertTo-SafeName 'AC/DC: Back?') -eq 'AC_DC_ Back_')
    & $chk 'crochets conservés' ((ConvertTo-SafeName 'Titre [Remix]') -eq 'Titre [Remix]')
    & $chk 'clé sans accents ni parenthèses' ((Get-NormKey 'Beyoncé - Halo (Official Video)') -eq 'beyonce halo')
    & $chk 'quoting espace' ((ConvertTo-ArgString 'a b') -eq '"a b"')
    & $chk 'quoting guillemets' ((ConvertTo-ArgString 'dit "salut"') -eq '"dit \"salut\""')
    & $chk 'quoting antislash final' ((ConvertTo-ArgString 'C:\x y\') -eq '"C:\x y\\"')
    $meta = Get-Meta @{ title = 'Daft Punk - Get Lucky (Official Audio)'; uploader = 'Daft Punk' } $null
    & $chk 'artiste/titre extraits du titre' ($meta.Artist -eq 'Daft Punk' -and $meta.Title -eq 'Get Lucky')
    $meta2 = Get-Meta @{ title = 'X'; uploader = 'Bob - Topic'; track = 'Piste'; album = 'Alb'; track_number = 3 } $null
    & $chk 'chaîne « - Topic » = artiste' ($meta2.Artist -eq 'Bob' -and $meta2.Album -eq 'Alb' -and $meta2.TrackNo -eq 3)
    & $chk 'durée formatée' ((Format-Duration 221) -eq '3:41')
    & $chk 'erreur anti-robot reconnue' ((Get-FriendlyError "ERROR: [youtube] x: Sign in to confirm you're not a bot") -match 'anti-robot')

    # -- tests avec les vrais outils FFmpeg (si présents) --
    $haveFf = (Test-Path -LiteralPath $script:FFMPEG) -or ($null -ne (Get-Command $script:FFMPEG -ErrorAction SilentlyContinue))
    if ($haveFf) {
        $tmp = Join-Path ([IO.Path]::GetTempPath()) ('immersion_selftest_' + [guid]::NewGuid().ToString('N').Substring(0, 6))
        [void](New-Item -ItemType Directory -Path $tmp -Force)
        $gen = { param($name, $codecArgs) $p = Join-Path $tmp $name; [void](Invoke-Tool $script:FFMPEG (@('-v', 'error', '-y', '-f', 'lavfi', '-i', 'anoisesrc=d=8:c=pink:r=48000:a=0.3') + $codecArgs + @($p)) 60); $p }
        $fl = & $gen 'a.flac' @('-c:a', 'flac')
        $op = & $gen 'b.opus' @('-c:a', 'libopus', '-b:a', '128k')
        $m3 = & $gen 'c.mp3' @('-c:a', 'libmp3lame', '-b:a', '192k')
        $p1 = Get-Probe $fl; $t1 = Get-TrueFormat $p1
        & $chk 'ffprobe FLAC : format réel FLAC, pas Atmos' ($t1.Label -match 'FLAC' -and -not $t1.Atmos -and $t1.Quality -ge 3)
        $p2 = Get-Probe $op; $t2 = Get-TrueFormat $p2
        & $chk 'ffprobe Opus : qualité 2' ($t2.Label -match 'Opus' -and $t2.Quality -eq 2)
        $p3 = Get-Probe $m3; $t3 = Get-TrueFormat $p3
        & $chk 'ffprobe MP3 : qualité 1' ($t3.Label -match 'MP3' -and $t3.Quality -eq 1)
        $dOk = Test-Decode $fl $p1.Duration
        & $chk 'intégrité : fichier sain accepté' $dOk.Ok
        foreach ($src in @($fl, $op)) {
            $bad = Join-Path $tmp ('corrompu' + [IO.Path]::GetExtension($src))
            $bytes = [IO.File]::ReadAllBytes($src)
            $mid = [int]($bytes.Length / 2)
            for ($i = $mid; $i -lt ($mid + 300); $i++) { $bytes[$i] = $bytes[$i] -bxor 0xFF }
            [IO.File]::WriteAllBytes($bad, $bytes)
            $dBad = Test-Decode $bad 8
            & $chk ('intégrité : fichier corrompu détecté ({0})' -f [IO.Path]::GetExtension($src)) (-not $dBad.Ok)
        }
        $dOp = Test-Decode $op $p2.Duration
        & $chk 'intégrité : Opus sain accepté' $dOp.Ok
        # rangement avec crochets dans le nom
        $script:Dir.Music = Join-Path $tmp 'Musique'
        $meta3 = [pscustomobject]@{ Artist = 'Artiste feat. Invité'; Title = 'Titre [Remix] ?'; Album = 'Singles'; TrackNo = 0; Year = '' }
        $src1 = Join-Path $tmp 'src1.flac'; Copy-Item -LiteralPath $fl -Destination $src1
        $dest1 = Move-ToLibrary $src1 $meta3 'FLAC'
        & $chk 'rangement : fichier présent (noms avec [ ] et ?)' (Test-Path -LiteralPath $dest1)
        $src2 = Join-Path $tmp 'src2.flac'; Copy-Item -LiteralPath $fl -Destination $src2
        $dest2 = Move-ToLibrary $src2 $meta3 'FLAC'
        & $chk 'rangement : collision gérée sans écrasement' ($dest2 -ne $dest1 -and (Test-Path -LiteralPath $dest1) -and (Test-Path -LiteralPath $dest2))
        & $chk 'rangement : artiste sans « feat. »' ($dest1 -match 'Artiste[\\/]Singles')
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    } else { Write-Host '  (FFmpeg absent : tests de vérification ignorés)' -ForegroundColor DarkGray }

    $color = 'Green'
    if ($script:T.Fail -gt 0) { $color = 'Red' }
    Write-Host ("SELFTEST : {0} réussi(s), {1} échec(s)" -f $script:T.Pass, $script:T.Fail) -ForegroundColor $color
    return [int]$script:T.Fail
}

# ---------------------------------------------------------------------------
# 9. Point d'entrée
# ---------------------------------------------------------------------------
if ($NoMain) { return }
if ($SelfTest) {
    $rc = @(Invoke-SelfTest)
    exit [int]$rc[-1]
}
Start-Main
