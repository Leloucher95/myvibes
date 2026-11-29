#Requires -Version 5.1
<#
.SYNOPSIS
  Module INDÉPENDANT de recherche étendue : ajoute des sources complémentaires au téléchargeur existant.
.DESCRIPTION
  - N'ALTÈRE RIEN : Immersion.ps1 est chargé en lecture seule (-NoMain) et ses fonctions sont réutilisées.
  - Le téléchargement reste celui du moteur existant (Invoke-Pipeline) : aucune logique de téléchargement ici.
  - Services de streaming / d'achat (TIDAL, Amazon Music, Apple Music, Spotify, Qobuz) : page officielle
    uniquement. Aucun contournement de DRM, d'authentification, d'abonnement ou de limitation.
  - Une panne d'une source n'interrompt jamais les autres.
  - Fichiers propres au module (dans Telechargeur_Data\Config) : sources_etendues.json,
    cache_sources_etendues.json, historique_recherches_etendues.jsonl
  Fichier à enregistrer en UTF-8 AVEC BOM. Auto-test : powershell -File Sources_Etendues.ps1 -SelfTest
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

# Les paramètres du moteur portent les mêmes noms : on mémorise les nôtres AVANT de le charger
$ExtSelfTest = $SelfTest.IsPresent
$ExtNoMain = $NoMain.IsPresent
$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'

$extHere = $PSScriptRoot
if (-not $extHere) { $extHere = (Get-Location).Path }
$extEngine = Join-Path $extHere 'Immersion.ps1'
if (-not (Test-Path -LiteralPath $extEngine)) {
    Write-Host '  [ERREUR] Immersion.ps1 est introuvable à côté de ce module.' -ForegroundColor Red
    exit 1
}
$extFw = @{ NoMain = $true }
if ($DataDir) { $extFw.DataDir = $DataDir }
if ($YtDlp) { $extFw.YtDlp = $YtDlp }
if ($FfDir) { $extFw.FfDir = $FfDir }
if ($FfmpegPath) { $extFw.FfmpegPath = $FfmpegPath }
if ($FfprobePath) { $extFw.FfprobePath = $FfprobePath }
if ($Deno.IsPresent) { $extFw.Deno = $true }
. $extEngine @extFw     # charge les fonctions du moteur existant, sans rien exécuter ni modifier

# ---------------------------------------------------------------------------
# 0. Fichiers propres au module (séparés de ceux du moteur)
# ---------------------------------------------------------------------------
$script:ExtCfgFile = Join-Path $script:Dir.Cfg 'sources_etendues.json'
$script:ExtCacheFile = Join-Path $script:Dir.Cfg 'cache_sources_etendues.json'
$script:ExtHistFile = Join-Path $script:Dir.Cfg 'historique_recherches_etendues.jsonl'
$script:ExtHttpMock = $null     # tests : remplace les requêtes HTTP
$script:ExtYtMock = $null       # tests : remplace les appels yt-dlp de recherche
$script:ExtNoCache = $false

# ---------------------------------------------------------------------------
# 1. Configuration (séparée, éditable) : les 12 sources demandées + moteur existant
# ---------------------------------------------------------------------------
function Get-ExtDefaultConfig {
    $src = @(
        [ordered]@{ id = 'engine'; name = 'Moteur existant (YouTube, SoundCloud)'; connector = 'engine'; enabled = $true; group = 'moteur'; url = ''; note = 'Recherche habituelle du téléchargeur, inchangée.' },
        [ordered]@{ id = 'apple'; name = 'Apple Music'; connector = 'itunes'; enabled = $true; group = 'plateforme'; url = 'https://music.apple.com/'; note = 'API publique officielle iTunes Search. Streaming : page officielle uniquement.' },
        [ordered]@{ id = 'tidal'; name = 'TIDAL'; connector = 'weblink'; enabled = $true; group = 'plateforme'; url = 'https://tidal.com/'; site = 'tidal.com'; linkVariants = @('', 'Dolby Atmos'); note = 'Pas de recherche publique sans compte. Streaming : page officielle uniquement.' },
        [ordered]@{ id = 'tidal-atmos'; name = 'TIDAL Dolby Atmos'; platform = 'TIDAL'; connector = 'page'; enabled = $true; group = 'reference'; url = 'https://tidal.com/partners/dolbyatmos'; note = 'Page d''information : le Dolby Atmos TIDAL se lit en streaming avec un abonnement.' },
        [ordered]@{ id = 'amazon'; name = 'Amazon Music'; connector = 'weblink'; enabled = $true; group = 'plateforme'; url = 'https://music.amazon.com/'; site = 'music.amazon.com'; linkVariants = @('', 'Dolby Atmos'); note = 'Pas de recherche publique sans compte. Streaming : page officielle uniquement.' },
        [ordered]@{ id = 'spotify'; name = 'Spotify'; connector = 'weblink'; enabled = $true; group = 'plateforme'; url = 'https://open.spotify.com/'; template = 'https://open.spotify.com/search/{q}'; linkVariants = @('', '8D'); note = 'Recherche ouverte dans le navigateur. Streaming : page officielle uniquement.' },
        [ordered]@{ id = 'spotify-8dtunes'; name = 'Spotify - recherche 8D Tunes'; platform = 'Spotify'; connector = 'page'; enabled = $true; group = 'reference'; url = 'https://open.spotify.com/search/8D%20Tunes'; note = 'Recherche Spotify « 8D Tunes » (streaming).' },
        [ordered]@{ id = 'qobuz'; name = 'Qobuz'; connector = 'weblink'; enabled = $true; group = 'plateforme'; url = 'https://www.qobuz.com/'; site = 'qobuz.com'; linkVariants = @('', 'Hi-Res'); note = 'Pas de recherche publique sans compte. Achat ou streaming : page officielle uniquement.' },
        [ordered]@{ id = 'qobuz-artist'; name = 'Qobuz - artiste 8D Tunes'; platform = 'Qobuz'; connector = 'page'; enabled = $true; group = 'reference'; url = 'https://www.qobuz.com/us-en/artist/8d-tunes/10568470'; note = 'Page artiste Qobuz (achat ou streaming).' },
        [ordered]@{ id = 'qobuz-album'; name = 'Qobuz - album Tokyo Drift 8D Audio'; platform = 'Qobuz'; connector = 'page'; enabled = $true; group = 'reference'; url = 'https://www.qobuz.com/us-en/album/tokyo-drift-8d-audio-8d-tunes/r3z4zfxohgi0b'; note = 'Page album Qobuz (achat ou streaming).' },
        [ordered]@{ id = 'yt-variants'; name = 'YouTube - variantes 8D / Atmos / Hi-Res'; connector = 'yt-variants'; enabled = $true; group = 'plateforme'; url = 'https://www.youtube.com/'; note = 'Variantes de recherche via yt-dlp (mentions des titres : non vérifiables sans analyse).' },
        [ordered]@{ id = 'yt-8d-results'; name = 'YouTube - recherche 8D Audio'; connector = 'yt-search-url'; enabled = $true; group = 'plateforme'; template = 'https://www.youtube.com/results?search_query={q}+8D+Audio+Full+Album'; note = 'Page de résultats YouTube « 8D Audio Full Album » filtrée par votre recherche.' },
        [ordered]@{ id = 'yt-8dtunes'; name = 'YouTube - chaîne 8D Tunes'; connector = 'yt-channel'; enabled = $true; group = 'plateforme'; url = 'https://www.youtube.com/@8DTUNES'; note = 'Vidéos de la chaîne (300 dernières) filtrées par votre recherche.' },
        [ordered]@{ id = 'bandcamp'; name = 'Bandcamp - recherche'; platform = 'Bandcamp'; connector = 'weblink'; enabled = $true; group = 'plateforme'; url = 'https://bandcamp.com/'; template = 'https://bandcamp.com/search?q={q}'; plus = $true; linkVariants = @('', '8d audio'); note = 'Le site refuse l''accès automatisé à sa recherche : ouverte dans votre navigateur.' },
        [ordered]@{ id = 'bc-8dmusic'; name = 'Bandcamp - album 8D Music'; platform = 'Bandcamp'; connector = 'bandcamp-album'; enabled = $true; group = 'reference'; url = 'https://432hz1.bandcamp.com/album/8d-music'; note = 'Album vendu (« all rights reserved »). Écoute en ligne ; téléchargement après achat.' },
        [ordered]@{ id = 'bc-8daudio'; name = 'Bandcamp - album 8D Audio'; platform = 'Bandcamp'; connector = 'bandcamp-album'; enabled = $true; group = 'reference'; url = 'https://432hz1.bandcamp.com/album/8d-audio'; note = 'Album vendu. Écoute en ligne ; téléchargement après achat.' }
    )
    return [ordered]@{
        version = 1
        appleCountry = 'fr'
        maxResultsPerSource = 12
        cacheHours = 6
        deepSearch = $false
        variantsDefault = @('8D Audio', 'Dolby Atmos', 'Spatial Audio', 'FLAC', 'artist:Full Album', 'artist:8D Audio')
        variantsDeep = @('8D Audio', '8D Music', '8D Bass Boosted', '8D Surround', 'Dolby Atmos', 'Spatial Audio', 'Lossless', 'Hi-Res', 'FLAC', 'WAV', 'Full Album', 'artist:Full Album', 'artist:8D Audio', 'artist:Dolby Atmos')
        sources = $src
    }
}

function Get-ExtConfig {
    $defJson = (Get-ExtDefaultConfig | ConvertTo-Json -Depth 6)
    if (-not (Test-Path -LiteralPath $script:ExtCfgFile)) {
        try { [IO.File]::WriteAllText($script:ExtCfgFile, $defJson, $script:UTF8) } catch {}
        return ($defJson | ConvertFrom-Json)
    }
    $cfg = $null
    try { $cfg = Get-Content -LiteralPath $script:ExtCfgFile -Raw -Encoding UTF8 | ConvertFrom-Json } catch { $cfg = $null }
    if ($null -eq $cfg -or $null -eq $cfg.PSObject.Properties['sources']) { return ($defJson | ConvertFrom-Json) }
    $def = $defJson | ConvertFrom-Json
    foreach ($k in @('appleCountry', 'maxResultsPerSource', 'cacheHours', 'deepSearch', 'variantsDefault', 'variantsDeep')) {
        if ($null -eq $cfg.PSObject.Properties[$k]) { Add-Member -InputObject $cfg -NotePropertyName $k -NotePropertyValue $def.$k }
    }
    return $cfg
}

function Save-ExtConfig {
    param($Cfg)
    try { [IO.File]::WriteAllText($script:ExtCfgFile, ($Cfg | ConvertTo-Json -Depth 6), $script:UTF8) } catch {}
}

# ---------------------------------------------------------------------------
# 2. Requête, variantes, liens
# ---------------------------------------------------------------------------
function ConvertTo-ExtUrlQuery {
    param([string]$S, [bool]$Plus = $false)
    $e = [Uri]::EscapeDataString("$S")
    if ($Plus) { $e = $e -replace '%20', '+' }
    return $e
}

function Split-ExtQuery {
    param([string]$Query)
    $full = ("$Query").Trim()
    $artist = $full
    $title = ''
    if ($full -match '^\s*(.+?)\s+[-–—]\s+(.+)$') { $artist = $Matches[1].Trim(); $title = $Matches[2].Trim() }
    $tokens = @((Get-PlainKey $full) -split ' ' | Where-Object { $_.Length -ge 2 })
    return [pscustomobject]@{ Full = $full; Artist = $artist; Title = $title; Tokens = $tokens }
}

# Variantes de recherche : « artist: » = appliquée à l'artiste seul, sinon à « Artiste - Titre »
function Get-ExtVariants {
    param($Q, [string[]]$List)
    $out = New-Object System.Collections.ArrayList
    $seen = @{}
    foreach ($v in $List) {
        $base = $Q.Full
        $name = "$v"
        if ($name -match '^artist:(.+)$') { $base = $Q.Artist; $name = $Matches[1] }
        $text = ($base + ' ' + $name).Trim()
        $k = (Get-PlainKey $text)
        if ($seen.ContainsKey($k)) { continue }
        $seen[$k] = $true
        [void]$out.Add([pscustomobject]@{ Name = $name; Text = $text })
    }
    return $out.ToArray()
}

# Normalisation d'URL pour ne dédoublonner que les doublons EXACTS
function Get-ExtNormUrl {
    param([string]$Url)
    $u = "$Url".Trim()
    if (-not $u) { return '' }
    if ($u -match '(?i)(?:youtube\.com/watch\?(?:[^#]*&)?v=|youtu\.be/)([A-Za-z0-9_-]{6,})') { return ('youtube:' + $Matches[1]) }
    $u = $u -replace '#.*$', ''
    if ($u -match '^([^?]*)\?(.*)$') {
        $base = $Matches[1]; $qs = $Matches[2]
        $keep = @($qs -split '&' | Where-Object { $_ -and $_ -notmatch '^(from|search_item_id|utm_[a-z]+|uo|ls|app|at|ct|action)=' })
        if ($keep.Count -gt 0) { $u = $base + '?' + ($keep -join '&') } else { $u = $base }
    }
    return $u.TrimEnd('/').ToLowerInvariant()
}

# ---------------------------------------------------------------------------
# 3. Résultats : un format commun à toutes les sources
# ---------------------------------------------------------------------------
# Mentions lues dans les TITRES : ce sont des déclarations, jamais des preuves.
function Get-ExtTags {
    param([string]$Text)
    $t = ("$Text").ToLowerInvariant()
    $tags = New-Object System.Collections.ArrayList
    if ($t -match 'binaural|\b(8|9|16)d\b') { [void]$tags.Add('8D') }
    if ($t -match 'dolby\s*atmos|\batmos\b') { [void]$tags.Add('Atmos') }
    if ($t -match '360\s*reality\s*audio|360ra') { [void]$tags.Add('360RA') }
    if ($t -match 'dts[:\s\-]?x\b') { [void]$tags.Add('DTS:X') }
    if ($t -match 'spatial\s*audio|3d\s*audio') { [void]$tags.Add('Spatial') }
    if ($t -match 'hi[\s\-]?res') { [void]$tags.Add('Hi-Res') }
    if ($t -match '\bflac\b') { [void]$tags.Add('FLAC') }
    if ($t -match '\bwav\b') { [void]$tags.Add('WAV') }
    if ($t -match 'lossless') { [void]$tags.Add('Lossless') }
    if ($t -match 'full\s*album|\balbum\b') { [void]$tags.Add('Album') }
    return $tags.ToArray()
}

function Get-ExtTypeLabel {
    param($E)
    if ($E.Kind -eq 'reference') { return 'Référence' }
    if ($E.Kind -eq 'link') { return 'Lien de recherche' }
    $parts = New-Object System.Collections.ArrayList
    $tags = @($E.Tags)
    if ($tags -contains '8D') { [void]$parts.Add('8D (déclaré)') }
    foreach ($a in @('Atmos', '360RA', 'DTS:X', 'Spatial')) { if ($tags -contains $a) { [void]$parts.Add($a + ' (mention)') } }
    $hr = @($tags | Where-Object { $_ -in @('Hi-Res', 'FLAC', 'WAV', 'Lossless') })
    if ($hr.Count -gt 0) { [void]$parts.Add('Hi-Res/Lossless (mention)') }
    if ($E.Verified -and $E.Spatial -ge 6) { [void]$parts.Add('multicanal réel') }
    if ($E.Verified -and $E.Quality -ge 3) { [void]$parts.Add('sans perte vérifié') }
    if ($parts.Count -eq 0) { return 'Standard' }
    return ($parts -join ' + ')
}

function New-ExtEntry {
    param([string]$Platform, [string]$Source, [string]$Title, [string]$Artist = '', [string]$Album = '', [double]$Duration = 0,
        [string]$Url, [string]$Action = 'page', [string]$Via = '', [string]$Note = '', [string]$Kind = 'result',
        [bool]$CanAnalyze = $false, [int]$Order = 50)
    $e = [pscustomobject]@{
        Platform = $Platform; Source = $Source; Title = $Title; Artist = $Artist; Album = $Album; Duration = $Duration
        Url = $Url; Action = $Action; Via = $Via; Note = $Note; Kind = $Kind; CanAnalyze = $CanAnalyze; Order = $Order
        Tags = @(Get-ExtTags ($Title + ' ' + $Album)); Type = ''; Verification = ''; Verified = $false; Spatial = 0; Quality = 0; Sources = @($Source)
    }
    if ($e.Kind -eq 'result') {
        if ($e.CanAnalyze) { $e.Verification = 'non analysé (touche A pour analyser les flux)' } else { $e.Verification = 'non vérifiable : streaming ou achat' }
        if (@($e.Tags | Where-Object { $_ -in @('8D', 'Atmos', '360RA', 'DTS:X', 'Spatial', 'Hi-Res', 'FLAC', 'WAV', 'Lossless') }).Count -gt 0) {
            $e.Verification = 'mention dans le titre, non vérifiée'
            if ($e.CanAnalyze) { $e.Verification += ' (touche A)' }
        }
    }
    $e.Type = Get-ExtTypeLabel $e
    return $e
}

# Doublons EXACTS seulement : même lien normalisé, ou même plateforme + titre + artiste + durée.
# Les versions différentes d'une même chanson sont conservées.
function Merge-ExtEntries {
    param([object[]]$Entries)
    $byUrl = @{}
    $byKey = @{}
    $out = New-Object System.Collections.ArrayList
    foreach ($e in $Entries) {
        $nu = Get-ExtNormUrl $e.Url
        $kk = ''
        if ($e.Kind -eq 'result') { $kk = (Get-PlainKey $e.Platform) + '|' + (Get-PlainKey $e.Title) + '|' + (Get-PlainKey $e.Artist) + '|' + [Math]::Round($e.Duration) }
        $dup = $null
        if ($nu -and $byUrl.ContainsKey($nu)) { $dup = $byUrl[$nu] }
        elseif ($kk -and $byKey.ContainsKey($kk)) { $dup = $byKey[$kk] }
        if ($null -ne $dup) {
            foreach ($s in @($e.Sources)) { if (@($dup.Sources) -notcontains $s) { $dup.Sources = @($dup.Sources) + $s } }
            if ($e.Verified -and -not $dup.Verified) { $dup.Verified = $true; $dup.Verification = $e.Verification; $dup.Spatial = $e.Spatial; $dup.Quality = $e.Quality; $dup.Type = $e.Type }
            continue
        }
        if ($nu) { $byUrl[$nu] = $e }
        if ($kk) { $byKey[$kk] = $e }
        [void]$out.Add($e)
    }
    return @($out | Sort-Object -Property @{ Expression = { $_.Order } }, @{ Expression = { $_.Seq } })
}

# ---------------------------------------------------------------------------
# 4. Cache (fichier séparé) et historique des recherches étendues
# ---------------------------------------------------------------------------
function Read-ExtCacheStore {
    if (-not (Test-Path -LiteralPath $script:ExtCacheFile)) { return @{} }
    try {
        $j = Get-Content -LiteralPath $script:ExtCacheFile -Raw -Encoding UTF8 | ConvertFrom-Json
        $h = @{}
        foreach ($p in $j.PSObject.Properties) { $h[$p.Name] = $p.Value }
        return $h
    } catch { return @{} }
}

function Get-ExtCache {
    param([string]$Key, [double]$Hours)
    if ($script:ExtNoCache -or $Hours -le 0) { return $null }
    $st = Read-ExtCacheStore
    if (-not $st.ContainsKey($Key)) { return $null }
    $c = $st[$Key]
    try { $t = [DateTime]::Parse("$($c.t)", [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::RoundtripKind) } catch { return $null }
    if (((Get-Date).ToUniversalTime() - $t.ToUniversalTime()).TotalHours -gt $Hours) { return $null }
    return , @($c.e)
}

function Set-ExtCache {
    param([string]$Key, [object[]]$Entries)
    try {
        $st = Read-ExtCacheStore
        $st[$Key] = [pscustomobject]@{ t = (Get-Date).ToUniversalTime().ToString('o'); e = @($Entries) }
        if ($st.Count -gt 150) {
            $old = @($st.Keys | Sort-Object { $st[$_].t } | Select-Object -First ($st.Count - 150))
            foreach ($k in $old) { $st.Remove($k) }
        }
        [IO.File]::WriteAllText($script:ExtCacheFile, ($st | ConvertTo-Json -Depth 6), $script:UTF8)
    } catch {}
}

function Clear-ExtCache {
    if (Test-Path -LiteralPath $script:ExtCacheFile) { try { Remove-Item -LiteralPath $script:ExtCacheFile -Force } catch {} }
}

function Add-ExtHistory {
    param($Rec)
    try { [IO.File]::AppendAllText($script:ExtHistFile, (($Rec | ConvertTo-Json -Compress -Depth 5) + "`r`n"), $script:UTF8) } catch {}
}

function Read-ExtHistory {
    param([int]$Last = 20)
    if (-not (Test-Path -LiteralPath $script:ExtHistFile)) { return @() }
    $lines = @(Get-Content -LiteralPath $script:ExtHistFile -Encoding UTF8)
    if ($lines.Count -gt $Last) { $lines = $lines[($lines.Count - $Last)..($lines.Count - 1)] }
    $o = New-Object System.Collections.ArrayList
    foreach ($l in $lines) { if ($l -and $l.Trim()) { try { [void]$o.Add(($l | ConvertFrom-Json)) } catch {} } }
    return $o.ToArray()
}

# ---------------------------------------------------------------------------
# 5. Accès réseau (HTTP) : un seul point d'entrée, remplaçable pour les tests
# ---------------------------------------------------------------------------
function Invoke-ExtHttp {
    param([string]$Url, [int]$TimeoutSec = 20)
    if ($null -ne $script:ExtHttpMock) { return (& $script:ExtHttpMock $Url) }
    try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 } catch {}
    $req = [System.Net.HttpWebRequest]::Create($Url)
    $req.Timeout = $TimeoutSec * 1000
    $req.ReadWriteTimeout = $TimeoutSec * 1000
    $req.UserAgent = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) TelechargeurMusical/1.0'
    $req.AutomaticDecompression = [System.Net.DecompressionMethods]::GZip -bor [System.Net.DecompressionMethods]::Deflate
    $resp = $req.GetResponse()
    try {
        $sr = New-Object System.IO.StreamReader($resp.GetResponseStream(), $script:UTF8)
        return $sr.ReadToEnd()
    } finally { $resp.Close() }
}

# ---------------------------------------------------------------------------
# 6. Analyseurs de réponses (un par type de source)
# ---------------------------------------------------------------------------
function ConvertFrom-ExtItunes {
    param([string]$Json, $Ctx)
    $j = ConvertFrom-JsonLarge $Json
    $out = New-Object System.Collections.ArrayList
    foreach ($r in @(Get-Val $j 'results' @())) {
        if ($null -eq $r) { continue }
        $url = "$(Get-Val $r 'trackViewUrl' '')"
        if (-not $url) { continue }
        $ms = [double](Get-Val $r 'trackTimeMillis' 0)
        $bits = New-Object System.Collections.ArrayList
        $yr = "$(Get-Val $r 'releaseDate' '')"
        if ($yr.Length -ge 4) { [void]$bits.Add($yr.Substring(0, 4)) }
        $g = "$(Get-Val $r 'primaryGenreName' '')"
        if ($g) { [void]$bits.Add($g) }
        if ("$(Get-Val $r 'trackExplicitness' '')" -eq 'explicit') { [void]$bits.Add('explicite') }
        $tn = [int](Get-Val $r 'trackNumber' 0)
        if ($tn -gt 0) { [void]$bits.Add("piste $tn") }
        $note = 'Streaming Apple Music : page officielle uniquement. Atmos/Spatial Audio non vérifiable via l''API publique.'
        if ($bits.Count -gt 0) { $note = ($bits -join ' · ') + ' — ' + $note }
        [void]$out.Add((New-ExtEntry -Platform 'Apple Music' -Source $Ctx.SourceName -Title "$(Get-Val $r 'trackName' '')" -Artist "$(Get-Val $r 'artistName' '')" `
                    -Album "$(Get-Val $r 'collectionName' '')" -Duration ($ms / 1000) -Url $url -Action 'page' -Via $Ctx.Via -Note $note -Order $Ctx.Order))
    }
    return $out.ToArray()
}

# Sortie « flat » de yt-dlp (recherche, page de résultats, chaîne, album Bandcamp)
function ConvertFrom-ExtYtFlat {
    param([string]$Json, $Ctx)
    $j = ConvertFrom-JsonLarge $Json
    $out = New-Object System.Collections.ArrayList
    $albumTitle = "$(Get-Val $j 'title' '')"
    foreach ($e in @(Get-Val $j 'entries' @())) {
        if ($null -eq $e) { continue }
        $url = "$(Get-Val $e 'url' (Get-Val $e 'webpage_url' ''))"
        if (-not $url) { continue }
        $title = "$(Get-Val $e 'title' '')"
        $upl = "$(Get-Val $e 'channel' (Get-Val $e 'uploader' ''))"
        if ($Ctx.Tokens.Count -gt 0) {
            $hay = Get-PlainKey ($title + ' ' + $upl)
            $hit = 0
            foreach ($t in $Ctx.Tokens) { if ($hay.Contains($t)) { $hit++ } }
            if (($hit / $Ctx.Tokens.Count) -lt $Ctx.RelMin) { continue }
        }
        $artist = $upl
        if ($title -match '^\s*(.+?)\s+[-–—]\s+') { $artist = $Matches[1] }
        $act = 'engine'
        $can = $true
        $note = ''
        if ($Ctx.Platform -eq 'Bandcamp') {
            $act = 'page'
            $note = 'Bandcamp : écoute en ligne. Le téléchargement n''est proposé que si l''artiste l''offre (touche A pour le vérifier).'
        }
        [void]$out.Add((New-ExtEntry -Platform $Ctx.Platform -Source $Ctx.SourceName -Title $title -Artist $artist -Album $(if ($Ctx.Platform -eq 'Bandcamp') { $albumTitle } else { '' }) `
                    -Duration ([double](Get-Val $e 'duration' 0)) -Url $url -Action $act -Via $Ctx.Via -Note $note -CanAnalyze $can -Order $Ctx.Order))
    }
    return $out.ToArray()
}

# ---------------------------------------------------------------------------
# 7. Planification : chaque source produit des tâches réseau et/ou des liens statiques
# ---------------------------------------------------------------------------
function Get-ExtPlan {
    param($Cfg, $Q, [bool]$Deep)
    $tasks = New-Object System.Collections.ArrayList
    $static = New-Object System.Collections.ArrayList
    $n = [int]$Cfg.maxResultsPerSource
    if ($n -lt 3) { $n = 3 }
    $varList = @($Cfg.variantsDefault)
    if ($Deep) { $varList = @($Cfg.variantsDeep) }
    $variants = @(Get-ExtVariants $Q $varList)
    $order = 100
    foreach ($s in @($Cfg.sources)) {
        $order += 10
        if (-not $s.enabled) { continue }
        $conn = "$($s.connector)"
        $plat = "$($s.name)"
        if ($s.PSObject.Properties['platform'] -and $s.platform) { $plat = "$($s.platform)" }
        $base = @{ SourceName = "$($s.name)"; SourceId = "$($s.id)"; Order = $order; Tokens = @($Q.Tokens); RelMin = 0.5; Via = ''; Platform = '' }
        switch ($conn) {
            'itunes' {
                $cc = "$($Cfg.appleCountry)"
                if (-not $cc) { $cc = 'fr' }
                $terms = @($Q.Full)
                if ($Q.Title -and $Q.Artist) { $terms += $Q.Artist }
                foreach ($t in $terms) {
                    $url = 'https://itunes.apple.com/search?term=' + (ConvertTo-ExtUrlQuery $t $true) + '&media=music&entity=song&limit=' + $n + '&country=' + $cc
                    $c = $base.Clone(); $c.Via = $t
                    [void]$tasks.Add(@{ Source = $s; Kind = 'http'; Url = $url; Parser = 'itunes'; Ctx = $c; Key = ('http|' + $url) })
                }
            }
            'yt-variants' {
                $specs = New-Object System.Collections.ArrayList
                [void]$specs.Add([pscustomobject]@{ Name = ''; Text = $Q.Full })
                foreach ($v in $variants) { [void]$specs.Add($v) }
                foreach ($v in $specs) {
                    $c = $base.Clone(); $c.Platform = 'YouTube'; $c.Via = $v.Text
                    $args = @('--encoding', 'utf-8', '--no-warnings', '--flat-playlist', '--dump-single-json', ('ytsearch{0}:{1}' -f $n, $v.Text))
                    [void]$tasks.Add(@{ Source = $s; Kind = 'yt'; Args = $args; Parser = 'ytflat'; Ctx = $c; Key = ('yt|' + ($args -join ' ')) })
                }
            }
            'yt-search-url' {
                $u = ("$($s.template)").Replace('{q}', (ConvertTo-ExtUrlQuery $Q.Full $true))
                $c = $base.Clone(); $c.Platform = 'YouTube'; $c.Via = $Q.Full + ' + 8D Audio Full Album'
                $args = @('--encoding', 'utf-8', '--no-warnings', '--flat-playlist', '--dump-single-json', '--playlist-end', "$n", $u)
                [void]$tasks.Add(@{ Source = $s; Kind = 'yt'; Args = $args; Parser = 'ytflat'; Ctx = $c; Key = ('yt|' + ($args -join ' ')) })
            }
            'yt-channel' {
                $u = ("$($s.url)").TrimEnd('/') + '/videos'
                $c = $base.Clone(); $c.Platform = 'YouTube'; $c.RelMin = 0.6; $c.Via = 'chaîne'
                $args = @('--encoding', 'utf-8', '--no-warnings', '--flat-playlist', '--dump-single-json', '--playlist-end', '300', $u)
                [void]$tasks.Add(@{ Source = $s; Kind = 'yt'; Args = $args; Parser = 'ytflat'; Ctx = $c; Key = ('yt|' + ($args -join ' ')) })
            }
            'bandcamp-album' {
                $c = $base.Clone(); $c.Platform = 'Bandcamp'; $c.RelMin = 0.6; $c.Via = 'album'
                $args = @('--encoding', 'utf-8', '--no-warnings', '--flat-playlist', '--dump-single-json', "$($s.url)")
                [void]$tasks.Add(@{ Source = $s; Kind = 'yt'; Args = $args; Parser = 'ytflat'; Ctx = $c; Key = ('yt|' + ($args -join ' ')) })
                [void]$static.Add((New-ExtEntry -Platform $plat -Source "$($s.name)" -Title "$($s.name)" -Url "$($s.url)" -Action 'page' -Note "$($s.note)" -Kind 'reference' -Order ($order + 500)))
            }
            'weblink' {
                $lv = @($s.linkVariants)
                if ($lv.Count -eq 0) { $lv = @('') }
                foreach ($v in $lv) {
                    $text = ($Q.Full + ' ' + "$v").Trim()
                    $usePlus = ($s.PSObject.Properties['plus'] -and $s.plus)
                    $enc = ConvertTo-ExtUrlQuery $text $usePlus
                    if ($s.PSObject.Properties['template'] -and $s.template) { $url = ("$($s.template)").Replace('{q}', $enc) }
                    else { $url = 'https://duckduckgo.com/?q=' + (ConvertTo-ExtUrlQuery ('site:' + $s.site + ' ' + $text) $true) }
                    $label = 'Rechercher « ' + $text + ' » sur ' + $s.name
                    [void]$static.Add((New-ExtEntry -Platform $plat -Source "$($s.name)" -Title $label -Url $url -Action 'page' -Note "$($s.note) Page d'accueil : $($s.url)" -Kind 'link' -Order ($order + 300)))
                }
            }
            'page' {
                [void]$static.Add((New-ExtEntry -Platform $plat -Source "$($s.name)" -Title "$($s.name)" -Url "$($s.url)" -Action 'page' -Note "$($s.note)" -Kind 'reference' -Order ($order + 500)))
            }
            default { }   # 'engine' : traité à part
        }
    }
    return [pscustomobject]@{ Tasks = $tasks.ToArray(); Static = $static.ToArray() }
}

# ---------------------------------------------------------------------------
# 8. Exécution : chaque tâche est isolée ; une panne n'arrête jamais les autres
# ---------------------------------------------------------------------------
function Invoke-ExtParse {
    param($Task, [string]$Raw)
    switch ($Task.Parser) {
        'itunes' { return @(ConvertFrom-ExtItunes $Raw $Task.Ctx) }
        'ytflat' { return @(ConvertFrom-ExtYtFlat $Raw $Task.Ctx) }
        default { return @() }
    }
}

function Invoke-ExtTasks {
    param([object[]]$Tasks, [double]$CacheHours)
    $entries = New-Object System.Collections.ArrayList
    $stat = @{}
    foreach ($t in $Tasks) {
        $id = "$($t.Source.id)"
        if (-not $stat.ContainsKey($id)) { $stat[$id] = [pscustomobject]@{ Id = $id; Name = "$($t.Source.name)"; Count = 0; Errors = @(); Cached = 0; Tasks = 0 } }
        $stat[$id].Tasks++
    }
    $todo = New-Object System.Collections.ArrayList
    foreach ($t in $Tasks) {
        $c = $null
        try { $c = Get-ExtCache $t.Key $CacheHours } catch { $c = $null }
        if ($null -ne $c) {
            foreach ($x in @($c)) { [void]$entries.Add($x) }
            $stat["$($t.Source.id)"].Count += @($c).Count
            $stat["$($t.Source.id)"].Cached++
        } else { [void]$todo.Add($t) }
    }
    # --- yt-dlp en parallèle limité ---
    $yt = @($todo | Where-Object { $_.Kind -eq 'yt' })
    if ($yt.Count -gt 0) {
        $sets = New-Object System.Collections.ArrayList
        foreach ($t in $yt) {
            $a = @($t.Args)
            if ($script:UseDeno) { $a = @($a[0..($a.Count - 2)]) + @('--js-runtimes', 'deno') + @($a[$a.Count - 1]) }
            [void]$sets.Add([string[]]$a)
        }
        $res = @()
        if ($null -ne $script:ExtYtMock) {
            foreach ($s in $sets) {
                try { $res += , (& $script:ExtYtMock $s) } catch { $res += , ([pscustomobject]@{ Code = -1; Out = ''; Err = $_.Exception.Message; TimedOut = $false }) }
            }
        } else {
            $res = @(Invoke-ToolPool $script:YTDLP $sets.ToArray() 3 120 { param($d, $tot) Write-Step ("  Sources yt-dlp {0}/{1}" -f $d, $tot) })
            Write-Step ''
        }
        for ($i = 0; $i -lt $yt.Count; $i++) {
            $t = $yt[$i]; $r = $res[$i]; $id = "$($t.Source.id)"
            try {
                if ($null -eq $r -or $r.Code -ne 0 -or -not $r.Out) {
                    $why = 'échec'
                    if ($null -ne $r -and $r.TimedOut) { $why = 'délai dépassé' } elseif ($null -ne $r -and $r.Err) { $why = (Cut ((("$($r.Err)" -split "`n" | Where-Object { $_ -match 'ERROR' } | Select-Object -First 1) -replace '^.*ERROR:\s*', '')) 90) }
                    throw $why
                }
                $es = @(Invoke-ExtParse $t $r.Out)
                foreach ($x in $es) { [void]$entries.Add($x) }
                $stat[$id].Count += $es.Count
                Set-ExtCache $t.Key $es
            } catch {
                $stat[$id].Errors = @($stat[$id].Errors) + ("{0}" -f $_.Exception.Message)
                Write-Log ("source étendue [{0}] : {1}" -f $stat[$id].Name, $_.Exception.Message)
            }
        }
    }
    # --- HTTP, une requête après l'autre ---
    $http = @($todo | Where-Object { $_.Kind -eq 'http' })
    $k = 0
    foreach ($t in $http) {
        $k++
        $id = "$($t.Source.id)"
        Write-Step ("  Sources web {0}/{1} : {2}" -f $k, $http.Count, $t.Source.name)
        try {
            $raw = Invoke-ExtHttp $t.Url 20
            $es = @(Invoke-ExtParse $t "$raw")
            foreach ($x in $es) { [void]$entries.Add($x) }
            $stat[$id].Count += $es.Count
            Set-ExtCache $t.Key $es
        } catch {
            $stat[$id].Errors = @($stat[$id].Errors) + (Cut ("$($_.Exception.Message)" -replace '\s+', ' ') 90)
            Write-Log ("source étendue [{0}] : {1}" -f $stat[$id].Name, $_.Exception.Message)
        }
    }
    if ($http.Count -gt 0) { Write-Step '' }
    return [pscustomobject]@{ Entries = $entries.ToArray(); Status = @($stat.Values) }
}

# Connecteur « moteur existant » : réutilise Find-Candidates / Get-Versions SANS les modifier
function Get-ExtEngineEntries {
    param($Q, [int]$Order)
    $mode = "$($script:Set.Mode)"
    if ($mode -eq 'Manuel') { $mode = 'Immersion' }
    $cands = @(Find-Candidates $Q.Full $mode)
    if ($cands.Count -eq 0) { return @() }
    $vers = @(Get-Versions $cands)
    $ranked = @(Select-BestVersions $vers $mode)
    $out = New-Object System.Collections.ArrayList
    foreach ($v in $ranked) {
        $e = New-ExtEntry -Platform "$($v.Source)" -Source 'Moteur existant (YouTube, SoundCloud)' -Title "$($v.Title)" -Artist "$($v.Meta.Artist)" -Album "$($v.Meta.Album)" `
            -Duration ([double]$v.Duration) -Url "$($v.Url)" -Action 'engine' -Note "$($v.Remark)" -CanAnalyze $true -Order $Order
        $e.Verified = $true
        $e.Verification = "$($v.Fmt.Label)"
        $e.Spatial = [int]$v.Fmt.Spatial
        $e.Quality = [int]$v.Fmt.Quality
        $e.Type = Get-ExtTypeLabel $e
        [void]$out.Add($e)
    }
    return $out.ToArray()
}

# Recherche complète : moteur existant + nouvelles sources, fusionnées dans un seul espace de résultats
function Invoke-ExtSearch {
    param([string]$Query, $Cfg)
    $q = Split-ExtQuery $Query
    $statuses = New-Object System.Collections.ArrayList
    $all = New-Object System.Collections.ArrayList
    $deep = [bool]$Cfg.deepSearch
    # 1) moteur existant (isolé : s'il échoue, les nouvelles sources continuent)
    $eng = @($Cfg.sources | Where-Object { $_.connector -eq 'engine' -and $_.enabled })
    if ($eng.Count -gt 0) {
        $st = [pscustomobject]@{ Id = 'engine'; Name = "$($eng[0].name)"; Count = 0; Errors = @(); Cached = 0; Tasks = 1 }
        try {
            Say '  Moteur existant : recherche et analyse des flux…' Cyan
            $es = @(Get-ExtEngineEntries $q 110)
            foreach ($x in $es) { [void]$all.Add($x) }
            $st.Count = $es.Count
        } catch { $st.Errors = @($_.Exception.Message); Write-Log ("moteur existant (recherche étendue) : {0}" -f $_.Exception.Message) }
        [void]$statuses.Add($st)
    }
    # 2) nouvelles sources
    $plan = Get-ExtPlan $Cfg $q $deep
    Say ("  Nouvelles sources : {0} requête(s) réseau, {1} lien(s)…" -f @($plan.Tasks).Count, @($plan.Static).Count) Cyan
    $r = Invoke-ExtTasks @($plan.Tasks) ([double]$Cfg.cacheHours)
    foreach ($x in @($r.Entries)) { [void]$all.Add($x) }
    foreach ($x in @($plan.Static)) { [void]$all.Add($x) }
    foreach ($s in @($r.Status)) { [void]$statuses.Add($s) }
    # sources statiques : statut « lien »
    $seq = 0
    foreach ($x in $all) { $seq++; if ($null -eq $x.PSObject.Properties['Seq']) { Add-Member -InputObject $x -NotePropertyName Seq -NotePropertyValue $seq } }
    $merged = @(Merge-ExtEntries $all.ToArray())
    $rec = [ordered]@{ Date = (Get-Date -Format 'yyyy-MM-dd HH:mm'); Query = $q.Full; Deep = $deep; Total = $merged.Count; Sources = @($statuses | ForEach-Object { '{0}={1}{2}' -f $_.Id, $_.Count, $(if (@($_.Errors).Count -gt 0) { ' (erreur)' } else { '' }) }) }
    Add-ExtHistory $rec
    return [pscustomobject]@{ Entries = $merged; Statuses = $statuses.ToArray(); Query = $q }
}

# ---------------------------------------------------------------------------
# 9. Analyse d'un résultat et passage au téléchargement EXISTANT (si autorisé)
# ---------------------------------------------------------------------------
# Bandcamp : seul le flux d'écoute mp3-128 = pas de téléchargement offert. Autres formats = offre gratuite de l'artiste.
function Test-ExtFreeDownload {
    param($Version)
    $ids = @($Version.Formats | ForEach-Object { "$($_.FormatId)" })
    if ($ids.Count -eq 0) { return $false }
    return (@($ids | Where-Object { $_ -ne 'mp3-128' }).Count -gt 0)
}

function Invoke-ExtAnalyze {
    param($E)
    if (-not $E.CanAnalyze) { return 'Ce résultat n''est pas analysable (service de streaming ou lien).' }
    $mode = "$($script:Set.Mode)"
    if ($mode -eq 'Manuel') { $mode = 'Immersion' }
    $cand = [pscustomobject]@{ Url = $E.Url; Title = $E.Title; Uploader = $E.Artist; Duration = [double]$E.Duration; Source = $E.Platform; Idx = 0; Rel = 1.0 }
    $v = @(Get-Versions @($cand))
    if ($v.Count -eq 0) { return 'Analyse impossible : source indisponible ou protégée.' }
    $ver = $v[0]
    Resolve-Version $ver $mode
    $E.Verified = $true
    $E.Verification = "$($ver.Fmt.Label)"
    $E.Spatial = [int]$ver.Fmt.Spatial
    $E.Quality = [int]$ver.Fmt.Quality
    $E.CanAnalyze = $false
    if ($E.Platform -eq 'Bandcamp') {
        if (Test-ExtFreeDownload $ver) {
            $E.Action = 'engine'
            $E.Note = 'Téléchargement gratuit proposé par l''artiste : ' + $E.Verification
        } else {
            $E.Action = 'page'
            $E.Verification = 'Écoute seule (' + $E.Verification + ') : téléchargement non proposé, achat requis'
            $E.Note = 'Aucun téléchargement offert par l''artiste : page officielle uniquement.'
        }
    }
    $E.Type = Get-ExtTypeLabel $E
    return ''
}

function Invoke-ExtAction {
    param($E)
    if ($E.Action -eq 'engine') {
        Show-Header 'Recherche étendue  ›  Téléchargement'
        Say ('  {0}' -f $E.Title) White
        Say ('  Source : {0}   ·   {1}' -f $E.Platform, $E.Url) DarkGray
        if ($E.Platform -eq 'YouTube') { Say '  Le script ne peut pas vérifier que le téléchargement de cette vidéo est autorisé : cela relève de votre responsabilité.' Yellow }
        if ($E.Platform -eq 'SoundCloud') { Say '  SoundCloud : le fichier original n''est obtenu que si l''artiste a activé le téléchargement.' DarkGray }
        if ($E.Platform -eq 'Bandcamp') { Say '  Téléchargement gratuit offert par l''artiste.' Green }
        Say ''
        $mode = "$($script:Set.Mode)"
        [void](Invoke-Pipeline "$($E.Url)" $mode $true)    # moteur existant, inchangé
        Wait-Key
        return
    }
    Say ''
    Say ('  Page officielle : {0}' -f $E.Url) Cyan
    if ($E.Kind -ne 'reference' -and $E.Kind -ne 'link') { Say '  Streaming ou achat : ce script ne propose aucun fichier à télécharger pour ce résultat.' DarkGray }
    try { Start-Process "$($E.Url)" } catch { Say '  [!] Impossible d''ouvrir le navigateur. Utilisez C pour copier le lien.' Yellow }
}

# ---------------------------------------------------------------------------
# 10. Interface
# ---------------------------------------------------------------------------
function Get-ExtRowText {
    param($E, [int]$N, [int]$W)
    $plat = (Cut $E.Platform 12).PadRight(12)
    $typ = (Cut $E.Type 22).PadRight(22)
    $act = 'page'
    if ($E.Action -eq 'engine') { $act = 'télécharg.' }
    $label = $E.Title
    if ($E.Artist -and $E.Kind -eq 'result') { $label = '{0} — {1}' -f $E.Title, $E.Artist }
    $fixed = 3 + 1 + 12 + 1 + 22 + 1 + 9 + 3
    $wt = [Math]::Max(12, $W - $fixed)
    return ('{0,3} {1} {2} {3} {4}' -f $N, $plat, $typ, (Cut $act 9).PadRight(9), (Cut $label $wt))
}

# Affichage non interactif (tests, redirection) : tableau complet
function Show-ExtTable {
    param([object[]]$Entries)
    $w = Get-Width
    $i = 0
    foreach ($e in $Entries) { $i++; Say (Get-ExtRowText $e $i $w) Gray }
}

function Show-ExtStatuses {
    param([object[]]$Statuses)
    Say ''
    Say '  État des sources :' Cyan
    foreach ($s in $Statuses) {
        $err = @($s.Errors)
        if ($err.Count -gt 0 -and $s.Count -eq 0) { Say ('   [ERR] {0} : {1}' -f $s.Name, ($err -join ' ; ')) Red }
        elseif ($err.Count -gt 0) { Say ('   [!]   {0} : {1} résultat(s) avant fusion, avec erreur partielle : {2}' -f $s.Name, $s.Count, ($err -join ' ; ')) Yellow }
        else { $c = ''; if ($s.Cached -gt 0) { $c = ' (cache)' }; Say ('   [OK]  {0} : {1} résultat(s) avant fusion{2}' -f $s.Name, $s.Count, $c) Green }
    }
}

function Show-ExtDetail {
    param($E, [int]$W)
    Say ('  ' + ('─' * ($W - 2))) DarkGray
    Say ('  Titre        : {0}' -f (Cut $E.Title ($W - 18))) White
    if ($E.Artist -or $E.Album) { Say ('  Artiste/Album: {0}{1}' -f (Cut $E.Artist 40), $(if ($E.Album) { ' · ' + (Cut $E.Album 40) } else { '' })) Gray }
    $d = ''
    if ($E.Duration -gt 0) { $d = '  ·  durée ' + (Format-Duration $E.Duration) }
    $src = (@($E.Sources) -join ', ')
    Say ('  Plateforme   : {0}{1}  ·  via {2}' -f $E.Platform, $d, (Cut $src 50)) Gray
    Say ('  Lien direct  : {0}' -f (Cut $E.Url ($W - 18))) Cyan
    $vc = 'DarkGray'
    if ($E.Verified) { $vc = 'Green' }
    Say ('  Vérification : {0}' -f (Cut $E.Verification ($W - 18))) $vc
    if ($E.Note) { Say ('  Note         : {0}' -f (Cut $E.Note ($W - 18))) DarkGray }
    $a = 'Entrée : ouvrir la page officielle'
    if ($E.Action -eq 'engine') { $a = 'Entrée : télécharger avec le moteur existant' }
    Say ('  Action       : {0}' -f $a) Yellow
}

function Show-ExtResults {
    param($Result)
    $all = @($Result.Entries)
    if (-not (Test-Interactive)) { Show-ExtTable $all; Show-ExtStatuses $Result.Statuses; return }
    $idx = 0; $top = 0; $filter = ''
    $plats = @(@('') + @($all | ForEach-Object { $_.Platform } | Select-Object -Unique))
    $fi = 0
    $msg = ''
    while ($true) {
        $view = @($all)
        if ($filter) { $view = @($all | Where-Object { $_.Platform -eq $filter }) }
        if ($view.Count -eq 0) { $filter = ''; $fi = 0; $view = @($all) }
        if ($idx -ge $view.Count) { $idx = $view.Count - 1 }
        if ($idx -lt 0) { $idx = 0 }
        $w = Get-Width
        $h = 30
        try { $h = [Console]::WindowHeight } catch {}
        $rows = [Math]::Max(5, $h - 17)
        if ($idx -lt $top) { $top = $idx }
        if ($idx -ge ($top + $rows)) { $top = $idx - $rows + 1 }
        Show-Header 'Recherche étendue'
        $nres = @($all | Where-Object { $_.Kind -eq 'result' }).Count
        Say ('  « {0} » : {1} résultat(s), {2} lien(s) et référence(s)   ·   filtre : {3}' -f $Result.Query.Full, $nres, ($all.Count - $nres), $(if ($filter) { $filter } else { 'toutes les plateformes' })) Cyan
        Say ('  ' + '  #  ' + 'Plateforme'.PadRight(13) + 'Type'.PadRight(23) + 'Action'.PadRight(10) + 'Titre') DarkGray
        $last = [Math]::Min($view.Count, $top + $rows)
        for ($i = $top; $i -lt $last; $i++) {
            $t = Get-ExtRowText $view[$i] ($i + 1) ($w - 2)
            if ($i -eq $idx) { Write-Host (' ▶' + (Cut $t ($w - 1)).PadRight($w - 1)) -ForegroundColor Black -BackgroundColor Cyan }
            else {
                $c = 'Gray'
                if ($view[$i].Verified -and ($view[$i].Spatial -ge 6 -or $view[$i].Quality -ge 3)) { $c = 'Green' } elseif ($view[$i].Kind -ne 'result') { $c = 'DarkGray' }
                Write-Host (' ' + ' ' + (Cut $t ($w - 1))) -ForegroundColor $c
            }
        }
        Show-ExtDetail $view[$idx] $w
        if ($msg) { Say ('  ' + $msg) Yellow; $msg = '' }
        Say '  ↑↓ PgUp/PgDn · Entrée : action · A : analyser les flux · C : copier le lien · F : filtrer · S : état des sources · Échap : retour' DarkGray
        $k = [Console]::ReadKey($true)
        switch ($k.Key) {
            'UpArrow' { if ($idx -gt 0) { $idx-- } }
            'DownArrow' { if ($idx -lt $view.Count - 1) { $idx++ } }
            'PageUp' { $idx = [Math]::Max(0, $idx - $rows) }
            'PageDown' { $idx = [Math]::Min($view.Count - 1, $idx + $rows) }
            'Home' { $idx = 0 }
            'End' { $idx = $view.Count - 1 }
            'Escape' { return }
            'Enter' { Invoke-ExtAction $view[$idx]; $msg = 'Retour aux résultats.'; if ($view[$idx].Action -eq 'page') { Start-Sleep -Milliseconds 700 } }
            default {
                $c = "$($k.KeyChar)".ToLowerInvariant()
                if ($c -eq 'a') { $m = Invoke-ExtAnalyze $view[$idx]; if ($m) { $msg = $m } else { $msg = 'Flux analysés : voir « Vérification ».' } }
                elseif ($c -eq 'c') { try { Set-Clipboard -Value "$($view[$idx].Url)"; $msg = 'Lien copié dans le presse-papiers.' } catch { $msg = 'Copie impossible.' } }
                elseif ($c -eq 'f') { $fi = ($fi + 1) % $plats.Count; $filter = $plats[$fi]; $idx = 0; $top = 0 }
                elseif ($c -eq 's') { Show-ExtHeaderless; Show-ExtStatuses $Result.Statuses; Wait-Key }
            }
        }
    }
}

function Show-ExtHeaderless { if (Test-Interactive) { try { Clear-Host } catch {} } }

function Start-ExtSearch {
    $cfg = Get-ExtConfig
    while ($true) {
        Show-Header 'Recherche étendue'
        Say '  Saisissez « Artiste - Titre » ou un artiste. Vide = retour.' Gray
        $deepTxt = 'standard'
        if ($cfg.deepSearch) { $deepTxt = 'approfondie [nombreuses variantes : plus lent]' }
        Say ('  Recherche {0}   ·   le moteur existant est interrogé EN PLUS des nouvelles sources.' -f $deepTxt) DarkGray
        $q = "$(Read-Host '  ♪ Recherche étendue')".Trim().Trim('"')
        if (-not $q) { return }
        Say ''
        $res = Invoke-ExtSearch $q $cfg
        if (@($res.Entries).Count -eq 0) { Say '  [!] Aucun résultat.' Yellow; Show-ExtStatuses $res.Statuses; Wait-Key; continue }
        Show-ExtResults $res
        Say ''
        Say '  Entrée : nouvelle recherche   ·   Échap : retour' DarkGray
        if (-not (Test-Interactive)) { return }
        while ($true) {
            $k = [Console]::ReadKey($true)
            if ($k.Key -eq 'Enter') { break }
            if ($k.Key -eq 'Escape') { return }
        }
    }
}

function Show-ExtReferences {
    $cfg = Get-ExtConfig
    $items = @($cfg.sources | Where-Object { "$($_.url)" -or "$($_.template)" })
    while ($true) {
        Show-Header 'Recherche étendue  ›  Liens de référence'
        Say '  Ouvre la page officielle dans votre navigateur.' Gray
        $labels = @($items | ForEach-Object { ('{0,-40} {1}' -f (Cut $_.name 40), (Cut $(if ($_.url) { $_.url } else { $_.template }) 60)) }) + @('Retour')
        $i = Select-Menu -Items $labels -Footer '  Entrée : ouvrir · Échap : retour'
        if ($i -lt 0 -or $i -ge $items.Count) { return }
        $u = "$($items[$i].url)"
        if (-not $u) { $u = ("$($items[$i].template)").Replace('{q}', '') }
        try { Start-Process $u } catch { Say '  [!] Impossible d''ouvrir le navigateur.' Yellow; Wait-Key }
    }
}

function Show-ExtSources {
    $cfg = Get-ExtConfig
    while ($true) {
        Show-Header 'Recherche étendue  ›  Sources'
        $srcs = @($cfg.sources)
        $labels = @($srcs | ForEach-Object { ('{0} {1}' -f $(if ($_.enabled) { '[x]' } else { '[ ]' }), $_.name) }) + @('Retour')
        $i = Select-Menu -Items $labels -Footer '  Entrée : activer/désactiver · Échap : retour'
        if ($i -lt 0 -or $i -ge $srcs.Count) { return }
        $srcs[$i].enabled = -not [bool]$srcs[$i].enabled
        Save-ExtConfig $cfg
    }
}

function Show-ExtHistoryView {
    Show-Header 'Recherche étendue  ›  Historique'
    $h = @(Read-ExtHistory 20)
    if ($h.Count -eq 0) { Say '  Aucune recherche étendue pour le moment.' DarkGray; Wait-Key; return }
    foreach ($e in $h) { Say ('  {0}  {1,-40}  {2} résultat(s)' -f $e.Date, (Cut "$($e.Query)" 40), $e.Total) Gray }
    Say ''
    Say ('  Journal : {0}' -f $script:ExtHistFile) DarkGray
    Wait-Key
}

function Show-ExtSettings {
    $cfg = Get-ExtConfig
    while ($true) {
        Show-Header 'Recherche étendue  ›  Réglages'
        $onoff = { param($b) if ($b) { 'activée' } else { 'désactivée' } }
        $items = @(
            ('Recherche approfondie (toutes les variantes) : {0}' -f (& $onoff $cfg.deepSearch)),
            ('Pays du catalogue Apple Music : {0}' -f $cfg.appleCountry),
            ('Durée du cache : {0} h' -f $cfg.cacheHours),
            'Vider le cache',
            'Retour')
        $i = Select-Menu -Items $items -Footer '  Entrée : modifier · Échap : retour'
        switch ($i) {
            0 { $cfg.deepSearch = -not [bool]$cfg.deepSearch }
            1 { $cs = @('fr', 'us', 'gb', 'de', 'ca', 'be', 'ch'); $k = ([Array]::IndexOf($cs, "$($cfg.appleCountry)") + 1) % $cs.Count; $cfg.appleCountry = $cs[$k] }
            2 { $hs = @(0, 1, 6, 24); $k = ([Array]::IndexOf($hs, [int]$cfg.cacheHours) + 1) % $hs.Count; $cfg.cacheHours = $hs[$k] }
            3 { Clear-ExtCache; Say '  Cache vidé.' Green; Start-Sleep -Milliseconds 700 }
            default { return }
        }
        Save-ExtConfig $cfg
    }
}

function Start-ExtMain {
    Initialize-Environment
    $miss = @(Test-Tools)
    if ($miss.Count -gt 0) {
        Say ('  [ERREUR] Composants introuvables : {0}. Lancez d''abord telechargeur-complet.bat.' -f ($miss -join ', ')) Red
        exit 1
    }
    [void](Get-ExtConfig)
    while ($true) {
        Show-Header 'Recherche étendue'
        $items = @(
            'Recherche étendue  (moteur existant + nouvelles sources)',
            'Liens de référence  (TIDAL, Amazon, Apple, Spotify, Qobuz, Bandcamp, YouTube)',
            'Sources  (activer / désactiver)',
            'Historique des recherches étendues',
            'Réglages',
            'Retour')
        $i = Select-Menu -Items $items -Footer '  ↑ ↓ + Entrée  ·  chiffres 1-6  ·  Échap : retour'
        switch ($i) {
            0 { Start-ExtSearch }
            1 { Show-ExtReferences }
            2 { Show-ExtSources }
            3 { Show-ExtHistoryView }
            4 { Show-ExtSettings }
            default { exit 0 }
        }
    }
}

# ---------------------------------------------------------------------------
# 11. Auto-test du module (sans réseau) : powershell -File Sources_Etendues.ps1 -SelfTest
# ---------------------------------------------------------------------------
function Invoke-ExtSelfTest {
    $script:XT = @{ Pass = 0; Fail = 0 }
    $chk = {
        param([string]$Name, $Cond)
        if ($Cond) { $script:XT.Pass++ } else { $script:XT.Fail++; Write-Host ("  ÉCHEC : {0}" -f $Name) -ForegroundColor Red }
    }
    $script:Set = @{ Mode = 'Immersion'; Notify = $false; Candidates = 4; Include8D = $true; SoundCloud = $true; Confirm = $true }
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('ext_selftest_' + [guid]::NewGuid().ToString('N').Substring(0, 6))
    [void](New-Item -ItemType Directory -Path $tmp -Force)
    $script:Dir.Cfg = $tmp; $script:Dir.Log = $tmp
    $script:ExtCfgFile = Join-Path $tmp 'sources_etendues.json'
    $script:ExtCacheFile = Join-Path $tmp 'cache.json'
    $script:ExtHistFile = Join-Path $tmp 'hist.jsonl'

    # -- les 12 liens demandés figurent dans la configuration --
    $cfg = Get-ExtConfig
    $json = (Get-Content -LiteralPath $script:ExtCfgFile -Raw -Encoding UTF8)
    $wanted = @('https://tidal.com/', 'https://tidal.com/partners/dolbyatmos', 'https://music.amazon.com/', 'https://music.apple.com/',
        'https://www.youtube.com/results?search_query={q}+8D+Audio+Full+Album', 'https://open.spotify.com/search/8D%20Tunes', 'https://www.youtube.com/@8DTUNES',
        'https://bandcamp.com/search?q={q}', 'https://432hz1.bandcamp.com/album/8d-music', 'https://432hz1.bandcamp.com/album/8d-audio',
        'https://www.qobuz.com/us-en/artist/8d-tunes/10568470', 'https://www.qobuz.com/us-en/album/tokyo-drift-8d-audio-8d-tunes/r3z4zfxohgi0b')
    foreach ($w in $wanted) { & $chk ("config : source demandée présente : $w") ($json.Contains($w.Replace('/', '\/')) -or $json.Contains($w)) }
    & $chk 'config : le moteur existant est une source activée' (@($cfg.sources | Where-Object { $_.connector -eq 'engine' -and $_.enabled }).Count -eq 1)
    & $chk 'config : fichier créé séparément' (Test-Path -LiteralPath $script:ExtCfgFile)

    # -- requête, variantes, liens --
    $q = Split-ExtQuery 'The Weeknd - Blinding Lights'
    & $chk 'requête : artiste / titre séparés' ($q.Artist -eq 'The Weeknd' -and $q.Title -eq 'Blinding Lights')
    $vs = @(Get-ExtVariants $q @('8D Audio', 'Dolby Atmos', 'artist:Full Album'))
    & $chk 'variantes : texte attendu' ($vs[0].Text -eq 'The Weeknd - Blinding Lights 8D Audio' -and $vs[2].Text -eq 'The Weeknd Full Album')
    $plan = Get-ExtPlan $cfg $q $false
    $ytv = @($plan.Tasks | Where-Object { $_.Source.id -eq 'yt-variants' })
    & $chk 'plan : requête de base + variantes YouTube' ($ytv.Count -eq 7)
    $deepPlan = Get-ExtPlan $cfg $q $true
    & $chk 'plan approfondi : davantage de variantes' (@($deepPlan.Tasks | Where-Object { $_.Source.id -eq 'yt-variants' }).Count -gt $ytv.Count)
    $links = @($plan.Static | Where-Object { $_.Kind -eq 'link' })
    $sp = @($links | Where-Object { $_.Platform -eq 'Spotify' })[0]
    & $chk 'lien Spotify : recherche directe (%20)' ($sp.Url -eq 'https://open.spotify.com/search/The%20Weeknd%20-%20Blinding%20Lights')
    $td = @($links | Where-Object { $_.Platform -eq 'TIDAL' })
    & $chk 'lien TIDAL : recherche web limitée au site (aucune API inventée)' ($td.Count -eq 2 -and $td[0].Url -match '^https://duckduckgo\.com/\?q=site%3Atidal\.com\+The\+Weeknd')
    $bc = @($links | Where-Object { $_.Platform -eq 'Bandcamp' })
    & $chk 'Bandcamp : lien de recherche seulement (site : accès automatisé refusé)' ($bc.Count -eq 2 -and $bc[0].Action -eq 'page' -and $bc[1].Url -match '8d\+audio')
    $yu = @($plan.Tasks | Where-Object { $_.Source.id -eq 'yt-8d-results' })[0]
    & $chk 'YouTube 8D Audio Full Album : URL construite depuis votre lien' (@($yu.Args)[-1] -eq 'https://www.youtube.com/results?search_query=The+Weeknd+-+Blinding+Lights+8D+Audio+Full+Album')
    & $chk 'références : TIDAL Atmos, Qobuz x2, Spotify 8D Tunes, Bandcamp x2' (@($plan.Static | Where-Object { $_.Kind -eq 'reference' }).Count -eq 6)

    # -- analyseurs --
    $itJson = '{"resultCount":2,"results":[{"wrapperType":"track","kind":"song","artistName":"The Weeknd","trackName":"Blinding Lights","collectionName":"After Hours","trackViewUrl":"https://music.apple.com/fr/album/blinding-lights/1499378108?i=1499378112&uo=4","trackTimeMillis":200040,"releaseDate":"2019-11-29T12:00:00Z","primaryGenreName":"R&B/Soul","trackExplicitness":"notExplicit","trackNumber":9},{"wrapperType":"track","kind":"song","artistName":"X","trackName":"Blinding Lights (8D Audio)","collectionName":"Y","trackViewUrl":"https://music.apple.com/fr/album/z/1?i=2","trackTimeMillis":201000}]}'
    $ctx = @{ SourceName = 'Apple Music'; Via = 'x'; Order = 120; Tokens = @('the', 'weeknd'); RelMin = 0.5; Platform = '' }
    $ap = @(ConvertFrom-ExtItunes $itJson $ctx)
    & $chk 'Apple : 2 résultats analysés' ($ap.Count -eq 2 -and $ap[0].Album -eq 'After Hours' -and [Math]::Round($ap[0].Duration) -eq 200)
    & $chk 'Apple : action = page officielle, jamais un téléchargement' ($ap[0].Action -eq 'page' -and $ap[0].Url -match 'music\.apple\.com')
    & $chk 'Apple : mention 8D traitée comme déclaration non vérifiable' ($ap[1].Type -match '8D \(déclaré\)' -and $ap[1].Verification -match 'non vérifiée')
    $ytJson = '{"title":"Album X","entries":[{"url":"https://www.youtube.com/watch?v=AAAAAAAAAAA","title":"The Weeknd - Blinding Lights (8D Audio)","channel":"8D TUNES","duration":201},{"url":"https://www.youtube.com/watch?v=BBBBBBBBBBB","title":"Une autre chanson","channel":"Autre","duration":180},{"url":"https://youtu.be/AAAAAAAAAAA","title":"The Weeknd - Blinding Lights (8D Audio)","channel":"8D TUNES","duration":201}]}'
    $yctx = @{ SourceName = 'YouTube'; Via = 'v'; Order = 130; Tokens = @('the', 'weeknd', 'blinding', 'lights'); RelMin = 0.5; Platform = 'YouTube' }
    $yf = @(ConvertFrom-ExtYtFlat $ytJson $yctx)
    & $chk 'YouTube : hors-sujet filtré, résultats pertinents gardés' ($yf.Count -eq 2 -and @($yf | Where-Object { $_.Title -match 'autre' }).Count -eq 0)
    & $chk 'YouTube : 8D détecté dans le titre' ($yf[0].Tags -contains '8D' -and $yf[0].Action -eq 'engine')

    # -- fusion : doublons EXACTS seulement --
    $a = New-ExtEntry -Platform 'YouTube' -Source 'A' -Title 'Titre' -Artist 'Art' -Duration 200 -Url 'https://www.youtube.com/watch?v=ZZZZZZZZZZZ' -Order 100
    $b = New-ExtEntry -Platform 'YouTube' -Source 'B' -Title 'Titre' -Artist 'Art' -Duration 200 -Url 'https://youtu.be/ZZZZZZZZZZZ?t=3' -Order 110
    $c2 = New-ExtEntry -Platform 'YouTube' -Source 'C' -Title 'Titre (8D Audio)' -Artist 'Art' -Duration 200 -Url 'https://www.youtube.com/watch?v=YYYYYYYYYYY' -Order 120
    $d2 = New-ExtEntry -Platform 'YouTube' -Source 'D' -Title 'Titre' -Artist 'Art' -Duration 260 -Url 'https://www.youtube.com/watch?v=XXXXXXXXXXX' -Order 130
    $i = 0; foreach ($x in @($a, $b, $c2, $d2)) { $i++; Add-Member -InputObject $x -NotePropertyName Seq -NotePropertyValue $i }
    $m = @(Merge-ExtEntries @($a, $b, $c2, $d2))
    & $chk 'fusion : le doublon exact (même vidéo) est réduit à une ligne' ($m.Count -eq 3)
    & $chk 'fusion : les sources du doublon sont mémorisées' (@($m[0].Sources).Count -eq 2)
    & $chk 'fusion : les versions différentes (8D, autre durée) sont conservées' (@($m | Where-Object { $_.Title -match '8D' }).Count -eq 1 -and @($m | Where-Object { $_.Duration -eq 260 }).Count -eq 1)

    # -- isolation des pannes : une source en erreur n'arrête pas les autres --
    $script:ExtNoCache = $true
    $script:ExtHttpMock = { param($u) if ($u -match 'itunes') { throw 'HTTP 503 simulé' } else { return '{}' } }
    $script:ExtYtMock = { param($a) if (("$($a -join ' ')") -match 'Dolby') { return [pscustomobject]@{ Code = 1; Out = ''; Err = 'ERROR: simulé'; TimedOut = $false } } else { return [pscustomobject]@{ Code = 0; Out = '{"entries":[{"url":"https://www.youtube.com/watch?v=CCCCCCCCCCC","title":"The Weeknd - Blinding Lights","channel":"Topic","duration":200}]}'; Err = ''; TimedOut = $false } } }
    $r = Invoke-ExtTasks @($plan.Tasks) 0
    $stApple = @($r.Status | Where-Object { $_.Id -eq 'apple' })[0]
    $stYt = @($r.Status | Where-Object { $_.Id -eq 'yt-variants' })[0]
    & $chk 'pannes : Apple en erreur est signalé' (@($stApple.Errors).Count -gt 0 -and $stApple.Count -eq 0)
    & $chk 'pannes : les autres sources renvoient quand même leurs résultats' ($stYt.Count -ge 1 -and @($r.Entries).Count -ge 1)
    & $chk 'pannes : une variante en échec ne supprime pas les variantes voisines' (@($stYt.Errors).Count -ge 1 -and $stYt.Count -ge 1)
    $script:ExtHttpMock = $null; $script:ExtYtMock = $null; $script:ExtNoCache = $false

    # -- cache --
    Set-ExtCache 'cle|test' @((New-ExtEntry -Platform 'P' -Source 'S' -Title 'T' -Url 'u'))
    $cc = Get-ExtCache 'cle|test' 1
    & $chk 'cache : lecture dans la durée de validité' ($null -ne $cc -and @($cc).Count -eq 1)
    & $chk 'cache : durée 0 = désactivé' ($null -eq (Get-ExtCache 'cle|test' 0))

    # -- passage au téléchargement : jamais pour un simple résultat de streaming --
    & $chk 'streaming : Apple/Spotify/TIDAL/Amazon/Qobuz = page officielle' (@(@($ap) + @($links) | Where-Object { $_.Action -ne 'page' }).Count -eq 0)
    $vStream = [pscustomobject]@{ Formats = @([pscustomobject]@{ FormatId = 'mp3-128' }) }
    $vFree = [pscustomobject]@{ Formats = @([pscustomobject]@{ FormatId = 'mp3-128' }, [pscustomobject]@{ FormatId = 'flac' }) }
    & $chk 'Bandcamp : flux d''écoute seul = pas de téléchargement' (-not (Test-ExtFreeDownload $vStream))
    & $chk 'Bandcamp : formats offerts par l''artiste = téléchargement gratuit' (Test-ExtFreeDownload $vFree)
    $nu = Get-ExtNormUrl 'https://artist.bandcamp.com/track/x?from=search&search_item_id=1'
    & $chk 'URL normalisée sans paramètres de suivi' ($nu -eq 'https://artist.bandcamp.com/track/x')

    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    $col = 'Green'
    if ($script:XT.Fail -gt 0) { $col = 'Red' }
    Write-Host ("SELFTEST SOURCES ÉTENDUES : {0} réussi(s), {1} échec(s)" -f $script:XT.Pass, $script:XT.Fail) -ForegroundColor $col
    return [int]$script:XT.Fail
}

# ---------------------------------------------------------------------------
# 12. Point d'entrée
# ---------------------------------------------------------------------------
if ($ExtNoMain) { return }
if ($ExtSelfTest) {
    $rc = @(Invoke-ExtSelfTest)
    exit [int]$rc[-1]
}
Start-ExtMain
