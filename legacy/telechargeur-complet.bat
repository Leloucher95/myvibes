@echo off
for /f "tokens=2 delims=:" %%C in ('chcp') do set "OLDCP=%%C"
chcp 65001 >nul
setlocal EnableExtensions DisableDelayedExpansion
if defined OLDCP set "OLDCP=%OLDCP: =%"
title Téléchargeur musical - Immersion audio

rem ============================================================================
rem  TELECHARGEUR-COMPLET.BAT  -  point de lancement principal
rem  - prepare tout dans UN SEUL dossier : Telechargeur_Data\
rem  - lance le moteur immersif Immersion.ps1 [Windows PowerShell 5.1]
rem  - conserve l'ancien menu [Audio / Video MP4 / Lot] comme MODE CLASSIQUE,
rem    qui sert aussi de repli si le moteur est absent ou s'arrete.
rem  A enregistrer en UTF-8 SANS BOM, avec des fins de ligne CRLF.
rem ============================================================================

set "SCRIPT_DIR=%~dp0"
if "%SCRIPT_DIR:~-1%"=="\" set "SCRIPT_DIR=%SCRIPT_DIR:~0,-1%"
cd /d "%SCRIPT_DIR%"

set "DATA_DIR=%SCRIPT_DIR%\Telechargeur_Data"
set "BIN_DIR=%DATA_DIR%\bin"
set "DIR_MUSIQUE=%DATA_DIR%\Musique"
set "DIR_VIDEO=%DATA_DIR%\Videos"
set "CFG_DIR=%DATA_DIR%\Config"
set "LOG_DIR=%DATA_DIR%\Logs"
set "TMP_DIR=%DATA_DIR%\Temp"
set "LISTE=%DATA_DIR%\liens_a_telecharger.txt"
set "README=%DATA_DIR%\README.txt"
set "PS1=%SCRIPT_DIR%\Immersion.ps1"

rem Modeles de nom de fichier et options du MODE CLASSIQUE
set "OT_SINGLE=%%(title)s.%%(ext)s"
set "OT_PLAYLIST=%%(playlist_title)s\%%(playlist_index)02d - %%(title)s.%%(ext)s"
set "COMMON_OPTS=--embed-thumbnail --convert-thumbnails jpg --embed-metadata --windows-filenames --trim-filenames 180"

cls
echo ============================================================
echo    TÉLÉCHARGEUR MUSICAL  -  IMMERSION AUDIO
echo ============================================================
echo.
echo  Vérification des composants ...

rem ----------------------------------------------------------------------------
rem  Dossier unique et migration de l'ancienne organisation
rem ----------------------------------------------------------------------------
if not exist "%DATA_DIR%\" mkdir "%DATA_DIR%" >nul 2>&1
if not exist "%DATA_DIR%\" goto erreur_dossiers
for %%D in ("%BIN_DIR%" "%DIR_MUSIQUE%" "%DIR_VIDEO%" "%CFG_DIR%" "%LOG_DIR%" "%TMP_DIR%") do if not exist "%%~D\" mkdir "%%~D" >nul 2>&1
if not exist "%BIN_DIR%\" goto erreur_dossiers
if not exist "%DIR_MUSIQUE%\" goto erreur_dossiers
call :migrer

rem ----------------------------------------------------------------------------
rem  yt-dlp : detection, installation ou mise a jour silencieuse
rem ----------------------------------------------------------------------------
set "YTDLP="
if exist "%BIN_DIR%\yt-dlp.exe" set "YTDLP=%BIN_DIR%\yt-dlp.exe"
if not defined YTDLP for /f "delims=" %%P in ('where yt-dlp.exe 2^>nul') do if not defined YTDLP set "YTDLP=%%P"
if not defined YTDLP goto ytdlp_installer
"%YTDLP%" -U >nul 2>&1
goto ytdlp_verifier

:ytdlp_installer
echo  yt-dlp absent : téléchargement depuis les releases officielles GitHub ...
set "DL_URL=https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
set "DL_OUT=%BIN_DIR%\yt-dlp.exe"
call :telecharger_fichier
if not exist "%DL_OUT%" goto erreur_ytdlp
set "YTDLP=%DL_OUT%"

:ytdlp_verifier
"%YTDLP%" --version >nul 2>&1
if errorlevel 1 goto erreur_ytdlp

rem ----------------------------------------------------------------------------
rem  FFmpeg et FFprobe : dossier bin, PATH, winget, archive portable
rem ----------------------------------------------------------------------------
set "FFDIR="
set "CAND=%BIN_DIR%"
call :test_cand
if defined FFDIR goto ffmpeg_ok
for /f "delims=" %%P in ('where ffmpeg.exe 2^>nul') do if not defined FFDIR set "CAND=%%~dpP" & call :test_cand
if defined FFDIR goto ffmpeg_ok
call :chercher_winget
if defined FFDIR goto ffmpeg_ok

echo  FFmpeg absent : tentative d'installation via winget ...
where winget >nul 2>&1
if errorlevel 1 goto ffmpeg_portable
winget install --id Gyan.FFmpeg -e --silent --accept-source-agreements --accept-package-agreements >nul 2>&1
call :chercher_winget
if defined FFDIR goto ffmpeg_ok
echo  winget n'a pas abouti : bascule sur l'archive portable.

:ffmpeg_portable
echo  Téléchargement de l'archive portable de FFmpeg ...
echo  [fichier volumineux : cela peut prendre quelques minutes]
set "FFZIP=%TEMP%\ffmpeg_portable_ytdlp.zip"
set "FFTMP=%TEMP%\ffmpeg_portable_ytdlp"
if exist "%FFTMP%" rmdir /s /q "%FFTMP%" >nul 2>&1
set "DL_OUT=%FFZIP%"
set "DL_URL=https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip"
call :telecharger_fichier
if exist "%FFZIP%" goto ffmpeg_extraire
echo  Source principale indisponible : essai avec la source de secours ...
set "DL_URL=https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip"
call :telecharger_fichier
if not exist "%FFZIP%" goto ffmpeg_echec

:ffmpeg_extraire
echo  Extraction ...
mkdir "%FFTMP%" >nul 2>&1
tar -xf "%FFZIP%" -C "%FFTMP%" >nul 2>&1
if errorlevel 1 powershell -NoProfile -ExecutionPolicy Bypass -Command "Expand-Archive -LiteralPath $env:FFZIP -DestinationPath $env:FFTMP -Force"
for /r "%FFTMP%" %%F in (ffmpeg.exe ffprobe.exe) do if exist "%%F" copy /y "%%F" "%BIN_DIR%\" >nul
rmdir /s /q "%FFTMP%" >nul 2>&1
del /f /q "%FFZIP%" >nul 2>&1
set "CAND=%BIN_DIR%"
call :test_cand
if not defined FFDIR goto ffmpeg_echec

:ffmpeg_ok

rem ----------------------------------------------------------------------------
rem  Fichiers d'aide, Deno, puis lancement
rem ----------------------------------------------------------------------------
if not exist "%LISTE%" call :creer_liste
if not exist "%README%" call :creer_readme

set "JSRT="
set "DENO_TXT="
where deno >nul 2>&1
if errorlevel 1 goto deno_fin
set "JSRT=--js-runtimes deno"
set "DENO_TXT=, Deno"
:deno_fin

echo  Composants prêts : yt-dlp, FFmpeg%DENO_TXT%
timeout /t 1 /nobreak >nul

if exist "%PS1%" goto lancer_moteur
echo.
echo  [!] Moteur immersif introuvable : "%PS1%"
echo      Mode classique activé. Placez Immersion.ps1 à côté de ce script.
timeout /t 3 /nobreak >nul
goto menu_principal

rem ============================================================================
rem  MOTEUR IMMERSIF (PowerShell) : meme fenetre console, aucune fenetre en plus
rem  Codes de retour : 0 = quitter, 10 = mode classique, autre = repli classique
rem ============================================================================
:lancer_moteur
set "DENOARG="
if defined JSRT set "DENOARG=-Deno"
powershell -NoProfile -ExecutionPolicy Bypass -File "%PS1%" -DataDir "%DATA_DIR%" -YtDlp "%YTDLP%" -FfDir "%FFDIR%" %DENOARG%
set "PSRC=%ERRORLEVEL%"
if "%PSRC%"=="0" goto quitter
if "%PSRC%"=="10" goto menu_principal
echo.
echo  [!] Le moteur immersif s'est arrêté de façon inattendue [code %PSRC%].
echo      Passage au mode classique ...
timeout /t 3 /nobreak >nul
goto menu_principal

rem ============================================================================
rem  MODE CLASSIQUE  [ancien menu conserve]
rem ============================================================================
:menu_principal
cls
echo ============================================================
echo    MODE CLASSIQUE  -  yt-dlp + FFmpeg
echo ============================================================
echo.
echo    [1] Télécharger AUDIO        recherche par titre ou URL
echo    [2] Télécharger VIDÉO MP4    recherche par titre ou URL
echo    [3] Téléchargement par lot   liens_a_telecharger.txt
echo    [4] Quitter
echo    [5] Retour à l'interface immersive
echo    [6] Recherche étendue  [nouvelles sources]
echo.
set "PROMPT_TXT=   Votre choix [1-5] : "
call :lire
if "%REP%"=="1" goto choix_audio
if "%REP%"=="2" goto choix_video
if "%REP%"=="3" goto mode_lot
if "%REP%"=="4" goto quitter
if "%REP%"=="5" goto retour_moteur
if "%REP%"=="6" goto ext_sources
goto menu_principal

:retour_moteur
if exist "%PS1%" goto lancer_moteur
echo.
echo  Moteur immersif introuvable : "%PS1%"
timeout /t 2 /nobreak >nul
goto menu_principal

:choix_audio
set "MODE=AUDIO"
set "SUITE=saisie"
goto menu_qualite_audio

:choix_video
set "MODE=VIDEO"
set "SUITE=saisie"
goto menu_qualite_video

rem ============================================================================
rem  MENUS DE QUALITE DU MODE CLASSIQUE [affiches AVANT la recherche]
rem  Apres le choix, le script continue vers l'etiquette contenue dans SUITE.
rem ============================================================================
:menu_qualite_audio
cls
echo ============================================================
echo    QUALITÉ AUDIO  [mode classique]
echo ============================================================
echo.
echo    [1] Meilleure qualité originale, sans réencodage forcé   [best]
echo    [2] MP3 320 kbps                                         [mp3, 320K]
echo    [3] FLAC lossless                                        [flac]
echo    [0] Retour
echo.
echo    Note : [2] et [3] sont des CONVERSIONS. Elles ne restaurent pas la
echo    qualité d'origine : la source YouTube est déjà compressée avec perte.
echo    Pour une recherche de version réellement meilleure, utilisez
echo    l'interface immersive.
echo.
set "PROMPT_TXT=   Votre choix [0-3] : "
call :lire
if "%REP%"=="0" goto menu_principal
if "%REP%"=="1" goto q_audio_1
if "%REP%"=="2" goto q_audio_2
if "%REP%"=="3" goto q_audio_3
goto menu_qualite_audio

:q_audio_1
set "QUAL_LABEL=Meilleure qualité originale"
set "FMT=bestaudio/best"
set "FMT_EXTRA=-x --audio-format best"
goto %SUITE%

:q_audio_2
set "QUAL_LABEL=MP3 320 kbps"
set "FMT=bestaudio/best"
set "FMT_EXTRA=-x --audio-format mp3 --audio-quality 320K"
goto %SUITE%

:q_audio_3
set "QUAL_LABEL=FLAC lossless"
set "FMT=bestaudio/best"
set "FMT_EXTRA=-x --audio-format flac"
goto %SUITE%

:menu_qualite_video
cls
echo ============================================================
echo    QUALITÉ VIDÉO  [fusion en MP4]
echo ============================================================
echo.
echo    [1] Meilleure qualité disponible
echo    [2] 1080p maximum
echo    [3] 720p maximum
echo    [0] Retour
echo.
set "PROMPT_TXT=   Votre choix [0-3] : "
call :lire
if "%REP%"=="0" goto menu_principal
if "%REP%"=="1" goto q_video_1
if "%REP%"=="2" goto q_video_2
if "%REP%"=="3" goto q_video_3
goto menu_qualite_video

:q_video_1
set "QUAL_LABEL=Meilleure qualité disponible"
set "FMT=bv*+ba/b"
set "FMT_EXTRA=--merge-output-format mp4"
goto %SUITE%

:q_video_2
set "QUAL_LABEL=1080p maximum"
set "FMT=bv*[height<=1080]+ba/b[height<=1080]"
set "FMT_EXTRA=--merge-output-format mp4"
goto %SUITE%

:q_video_3
set "QUAL_LABEL=720p maximum"
set "FMT=bv*[height<=720]+ba/b[height<=720]"
set "FMT_EXTRA=--merge-output-format mp4"
goto %SUITE%

rem ============================================================================
rem  MODE CLASSIQUE : RECHERCHE / TELECHARGEMENT UNITAIRE [boucle]
rem ============================================================================
:saisie
echo.
echo  ------------------------------------------------------------
echo   Mode : %MODE%   -   Qualité : %QUAL_LABEL%
echo   Entrez un lien [http:// ou https://] ou un titre [Artiste - Titre].
echo   Laissez vide pour revenir au menu.
echo  ------------------------------------------------------------
set "PROMPT_TXT=   Recherche ou URL : "
call :lire
if not defined REP goto menu_principal
set "ENTREE=%REP%"
call :analyser_entree
set "PL_CHOIX="
if "%HAS_LIST%"=="0" goto saisie_lancer
if "%PURE_LIST%"=="1" goto saisie_pl_oui

:saisie_pl_question
echo.
echo   Cette URL contient aussi une playlist [paramètre list=].
echo    [1] Télécharger TOUTE la playlist       [--yes-playlist]
echo    [2] Télécharger uniquement ce morceau   [--no-playlist]
set "PROMPT_TXT=   Votre choix [1-2] : "
call :lire
if "%REP%"=="1" goto saisie_pl_oui
if "%REP%"=="2" goto saisie_pl_non
goto saisie_pl_question

:saisie_pl_oui
set "PL_CHOIX=1"
goto saisie_lancer

:saisie_pl_non
set "PL_CHOIX=2"

:saisie_lancer
call :definir_playlist
call :executer
goto saisie

rem ============================================================================
rem  MODE CLASSIQUE : TELECHARGEMENT PAR LOT [liens_a_telecharger.txt]
rem ============================================================================
:mode_lot
if not exist "%LISTE%" call :creer_liste
cls
echo ============================================================
echo    TÉLÉCHARGEMENT PAR LOT  [mode classique]
echo ============================================================
echo.
echo   Fichier : "%LISTE%"
echo   Une entrée par ligne : une URL ou un titre.
echo   Les lignes commençant par # et les lignes vides sont ignorées.
echo.
echo    [1] Lancer le lot
echo    [2] Ouvrir le fichier dans le Bloc-notes
echo    [0] Retour
echo.
set "PROMPT_TXT=   Votre choix [0-2] : "
call :lire
if "%REP%"=="0" goto menu_principal
if "%REP%"=="2" goto lot_editer
if not "%REP%"=="1" goto mode_lot

set /a LOT_TOTAL=0
for /f "usebackq tokens=* eol=#" %%L in ("%LISTE%") do set "LIGNE=%%L" & call :compter_ligne
if %LOT_TOTAL% GTR 0 goto lot_type
echo.
echo   Aucune entrée active dans le fichier. Ajoutez des liens ou des titres,
echo   sans # au début de la ligne, puis recommencez.
echo.
pause
goto mode_lot

:lot_editer
start "" notepad "%LISTE%"
goto mode_lot

:lot_type
cls
echo ============================================================
echo    LOT : %LOT_TOTAL% entrée[s] à traiter
echo ============================================================
echo.
echo    [1] Audio
echo    [2] Vidéo MP4
echo    [0] Retour
echo.
set "PROMPT_TXT=   Type de téléchargement [0-2] : "
call :lire
if "%REP%"=="0" goto mode_lot
if "%REP%"=="1" goto lot_audio
if "%REP%"=="2" goto lot_video
goto lot_type

:lot_audio
set "MODE=AUDIO"
set "SUITE=lot_playlist"
goto menu_qualite_audio

:lot_video
set "MODE=VIDEO"
set "SUITE=lot_playlist"
goto menu_qualite_video

:lot_playlist
cls
echo ============================================================
echo    LOT : PLAYLISTS
echo ============================================================
echo.
echo   Pour les URL qui contiennent une playlist [paramètre list=] :
echo    [1] Télécharger TOUTE la playlist       [--yes-playlist]
echo    [2] Télécharger uniquement la vidéo     [--no-playlist]
echo.
set "PROMPT_TXT=   Votre choix [1-2] : "
call :lire
if "%REP%"=="1" set "LOT_PL=1"
if "%REP%"=="2" set "LOT_PL=2"
if "%REP%"=="1" goto lot_lancer
if "%REP%"=="2" goto lot_lancer
goto lot_playlist

:lot_lancer
set /a LOT_N=0, LOT_OK=0, LOT_KO=0
for /f "usebackq tokens=* eol=#" %%L in ("%LISTE%") do set "LIGNE=%%L" & call :traiter_ligne
echo.
echo ============================================================
echo   Lot terminé : %LOT_OK% réussi[s], %LOT_KO% en erreur, sur %LOT_TOTAL%.
echo ============================================================
echo.
pause
goto menu_principal

rem ============================================================================
rem  SORTIES
rem ============================================================================
:erreur_ytdlp
echo.
echo  [ERREUR] Impossible d'obtenir un yt-dlp.exe fonctionnel.
echo           Vérifiez votre connexion Internet, ou téléchargez-le à la main :
echo           https://github.com/yt-dlp/yt-dlp/releases/latest
echo           puis placez yt-dlp.exe dans le dossier Telechargeur_Data\bin
goto fin_erreur

:ffmpeg_echec
echo.
echo  [ERREUR] Impossible d'installer FFmpeg et FFprobe automatiquement.
echo           Installez-les à la main [winget install Gyan.FFmpeg], ou copiez
echo           ffmpeg.exe et ffprobe.exe dans le dossier Telechargeur_Data\bin
echo           puis relancez ce script.
goto fin_erreur

:erreur_dossiers
echo.
echo  [ERREUR] Impossible de créer le dossier de travail :
echo           "%DATA_DIR%"
echo           Placez le script dans un dossier accessible en écriture.
goto fin_erreur

:fin_erreur
echo.
pause
goto quitter

:quitter
echo.
echo  À bientôt.
if defined OLDCP chcp %OLDCP% >nul 2>&1
endlocal
exit /b 0

rem ============================================================================
rem  SOUS-PROGRAMMES [ne jamais arriver ici par execution lineaire]
rem ============================================================================

rem --- Migration de l'ancienne organisation vers Telechargeur_Data ---
:migrer
for %%F in (yt-dlp.exe ffmpeg.exe ffprobe.exe) do if exist "%SCRIPT_DIR%\%%F" if not exist "%BIN_DIR%\%%F" move /y "%SCRIPT_DIR%\%%F" "%BIN_DIR%\" >nul
if exist "%SCRIPT_DIR%\liens_a_telecharger.txt" if not exist "%LISTE%" move /y "%SCRIPT_DIR%\liens_a_telecharger.txt" "%LISTE%" >nul
if exist "%SCRIPT_DIR%\README.txt" if not exist "%README%" move /y "%SCRIPT_DIR%\README.txt" "%README%" >nul
if exist "%SCRIPT_DIR%\Musique_ytdlp\" if not exist "%DIR_MUSIQUE%\_Ancien_Musique_ytdlp" move "%SCRIPT_DIR%\Musique_ytdlp" "%DIR_MUSIQUE%\_Ancien_Musique_ytdlp" >nul
if exist "%SCRIPT_DIR%\Videos_ytdlp\" if not exist "%DIR_VIDEO%\_Ancien_Videos_ytdlp" move "%SCRIPT_DIR%\Videos_ytdlp" "%DIR_VIDEO%\_Ancien_Videos_ytdlp" >nul
exit /b 0

rem --- Saisie utilisateur : texte d'invite dans PROMPT_TXT, resultat dans REP ---
:lire
set "REP="
set /p "REP=%PROMPT_TXT%"
if not defined REP exit /b 0
set "REP=%REP:"=%"
exit /b 0

rem --- Telechargement d'un fichier : DL_URL -> DL_OUT [curl.exe, sinon PowerShell] ---
:telecharger_fichier
if exist "%DL_OUT%" del /f /q "%DL_OUT%" >nul 2>&1
where curl.exe >nul 2>&1
if errorlevel 1 goto tf_powershell
curl.exe -L --fail --retry 3 --connect-timeout 20 -o "%DL_OUT%" "%DL_URL%"
if not errorlevel 1 exit /b 0
if exist "%DL_OUT%" del /f /q "%DL_OUT%" >nul 2>&1
:tf_powershell
powershell -NoProfile -ExecutionPolicy Bypass -Command "$ProgressPreference='SilentlyContinue'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing -Uri $env:DL_URL -OutFile $env:DL_OUT" >nul 2>&1
if errorlevel 1 if exist "%DL_OUT%" del /f /q "%DL_OUT%" >nul 2>&1
exit /b 0

rem --- Teste le dossier CAND : ffmpeg.exe ET ffprobe.exe presents -> FFDIR ---
:test_cand
if "%CAND:~-1%"=="\" set "CAND=%CAND:~0,-1%"
if exist "%CAND%\ffmpeg.exe" if exist "%CAND%\ffprobe.exe" set "FFDIR=%CAND%"
exit /b 0

rem --- Dossiers ou winget place ses raccourcis [le PATH de cette session n'est pas rafraichi] ---
:chercher_winget
set "CAND=%LOCALAPPDATA%\Microsoft\WinGet\Links"
call :test_cand
if defined FFDIR exit /b 0
set "CAND=%ProgramFiles%\WinGet\Links"
call :test_cand
exit /b 0

rem --- MODE CLASSIQUE : analyse de ENTREE [URL ou titre, presence de list=] ---
:analyser_entree
set "IS_URL=0"
set "HAS_LIST=0"
set "PURE_LIST=0"
set "TARGET=ytsearch1:%ENTREE%"
if /i "%ENTREE:~0,7%"=="http://" set "IS_URL=1"
if /i "%ENTREE:~0,8%"=="https://" set "IS_URL=1"
if "%IS_URL%"=="0" exit /b 0
set "TARGET=%ENTREE%"
echo "%ENTREE%"| findstr /i /c:"list=" >nul && set "HAS_LIST=1"
echo "%ENTREE%"| findstr /i /c:"/playlist?" >nul && set "PURE_LIST=1"
exit /b 0

rem --- MODE CLASSIQUE : options de playlist selon PL_CHOIX [1 = toute, 2 = un seul] ---
:definir_playlist
set "PL_OPT="
set "OT=%OT_SINGLE%"
if "%IS_URL%"=="0" exit /b 0
if "%HAS_LIST%"=="0" exit /b 0
if "%PURE_LIST%"=="1" set "PL_CHOIX=1"
if "%PL_CHOIX%"=="1" set "PL_OPT=--yes-playlist"
if "%PL_CHOIX%"=="1" set "OT=%OT_PLAYLIST%"
if "%PL_CHOIX%"=="2" set "PL_OPT=--no-playlist"
exit /b 0

rem --- MODE CLASSIQUE : lancement de yt-dlp ---
:executer
set "OUT_DIR=%DIR_MUSIQUE%"
if "%MODE%"=="VIDEO" set "OUT_DIR=%DIR_VIDEO%"
echo.
echo  Téléchargement en cours ...
echo  Cible : "%TARGET%"
echo.
"%YTDLP%" %JSRT% --ffmpeg-location "%FFDIR%" -f "%FMT%" %FMT_EXTRA% %COMMON_OPTS% %PL_OPT% -P "%OUT_DIR%" -o "%OT%" "%TARGET%"
set "RC=%ERRORLEVEL%"
echo.
if "%RC%"=="0" goto executer_ok
echo  [!] yt-dlp s'est terminé avec le code %RC% : au moins un élément a échoué.
exit /b %RC%
:executer_ok
echo  [OK] Terminé. Fichiers dans :
echo       "%OUT_DIR%"
exit /b 0

rem --- Lot classique : comptage des lignes actives ---
:compter_ligne
if not defined LIGNE exit /b 0
set "LIGNE=%LIGNE:"=%"
if not defined LIGNE exit /b 0
if "%LIGNE:~0,1%"=="#" exit /b 0
set /a LOT_TOTAL+=1
exit /b 0

rem --- Lot classique : traitement d'une ligne [valeur dans LIGNE] ---
:traiter_ligne
if not defined LIGNE exit /b 0
set "LIGNE=%LIGNE:"=%"
if not defined LIGNE exit /b 0
if "%LIGNE:~0,1%"=="#" exit /b 0
set /a LOT_N+=1
echo.
echo ------------------------------------------------------------
echo  [%LOT_N%/%LOT_TOTAL%] "%LIGNE%"
set "ENTREE=%LIGNE%"
call :analyser_entree
set "PL_CHOIX=%LOT_PL%"
call :definir_playlist
call :executer
if errorlevel 1 goto traiter_ko
set /a LOT_OK+=1
exit /b 0
:traiter_ko
set /a LOT_KO+=1
exit /b 0

rem --- Creation de liens_a_telecharger.txt ---
:creer_liste
>"%LISTE%" echo # ============================================================
>>"%LISTE%" echo #  LIENS_A_TELECHARGER.TXT  -  téléchargement par lot
>>"%LISTE%" echo # ============================================================
>>"%LISTE%" echo #
>>"%LISTE%" echo #  Une entrée par ligne :
>>"%LISTE%" echo #    - une URL complète [http:// ou https://]
>>"%LISTE%" echo #    - OU un titre à rechercher, par exemple : Artiste - Titre
>>"%LISTE%" echo #  Les lignes qui commencent par # sont ignorées, ainsi que les lignes vides.
>>"%LISTE%" echo #  Enregistrez ce fichier en UTF-8 [Bloc-notes : Enregistrer sous, encodage UTF-8].
>>"%LISTE%" echo #  Ce fichier sert au lot de l'interface immersive ET au lot du mode classique.
>>"%LISTE%" echo #
>>"%LISTE%" echo #  Exemples : retirez le # au début d'une ligne pour l'activer.
>>"%LISTE%" echo #
>>"%LISTE%" echo # https://www.youtube.com/watch?v=IDENTIFIANT_VIDEO
>>"%LISTE%" echo # https://www.youtube.com/playlist?list=IDENTIFIANT_PLAYLIST
>>"%LISTE%" echo # Artiste - Titre du morceau
>>"%LISTE%" echo # Autre artiste - Autre titre
>>"%LISTE%" echo #
>>"%LISTE%" echo # Vos liens et titres ci-dessous :
>>"%LISTE%" echo.
exit /b 0

rem --- Creation de README.txt ---
:creer_readme
>"%README%" echo ============================================================
>>"%README%" echo   TÉLÉCHARGEUR MUSICAL - IMMERSION AUDIO
>>"%README%" echo ============================================================
>>"%README%" echo.
>>"%README%" echo 1. ORGANISATION
>>"%README%" echo ---------------
>>"%README%" echo Tout ce que le script télécharge ou génère est regroupé dans le dossier
>>"%README%" echo Telechargeur_Data, à côté de telechargeur-complet.bat :
>>"%README%" echo   bin       yt-dlp.exe, ffmpeg.exe, ffprobe.exe
>>"%README%" echo   Musique   bibliothèque rangée par Artiste, puis Album [ou Singles]
>>"%README%" echo   Videos    vidéos du mode classique
>>"%README%" echo   Config    reglages.json et historique.jsonl
>>"%README%" echo   Logs      journaux détaillés [erreurs complètes de yt-dlp]
>>"%README%" echo   Temp      zone de travail, vidée automatiquement
>>"%README%" echo L'ancienne organisation [Musique_ytdlp, Videos_ytdlp, exe à la racine] est
>>"%README%" echo migrée automatiquement au premier lancement.
>>"%README%" echo Fichiers à conserver ensemble : telechargeur-complet.bat et Immersion.ps1.
>>"%README%" echo.
>>"%README%" echo 2. LANCEMENT
>>"%README%" echo ------------
>>"%README%" echo Double-cliquez sur telechargeur-complet.bat. Au premier lancement, il installe
>>"%README%" echo les composants manquants [connexion Internet nécessaire]. Ensuite le démarrage
>>"%README%" echo est silencieux : yt-dlp est mis à jour à chaque lancement.
>>"%README%" echo Si Immersion.ps1 est absent ou s'arrête, le MODE CLASSIQUE prend le relais.
>>"%README%" echo.
>>"%README%" echo 3. MODES DE QUALITÉ [interface immersive]
>>"%README%" echo ---------------------------------------
>>"%README%" echo Immersion maximale : flux réellement spatiaux d'abord, puis la meilleure qualité.
>>"%README%" echo Lossless : flux sans perte d'abord [FLAC, ALAC, WAV].
>>"%README%" echo Haute qualité : meilleur flux natif, sans réencodage, stéréo de préférence.
>>"%README%" echo Manuel : vous choisissez parmi toutes les versions trouvées.
>>"%README%" echo Le script ne réduit jamais la qualité pour gagner de la place.
>>"%README%" echo.
>>"%README%" echo 4. CE QUE LE SCRIPT PEUT ET NE PEUT PAS TROUVER
>>"%README%" echo ----------------------------------------------
>>"%README%" echo Les sources accessibles sans contourner de protection [YouTube, SoundCloud] ne
>>"%README%" echo proposent pas de Dolby Atmos, de Sony 360 Reality Audio ni de DTS:X. YouTube
>>"%README%" echo convertit en 5.1 ou en stéréo. Ces formats existent surtout dans des services
>>"%README%" echo protégés par DRM, que ce script ne contourne pas.
>>"%README%" echo Ce que le script détecte réellement : flux multicanal [5.1, 7.1], codecs
>>"%README%" echo E-AC-3, TrueHD, DTS ou MPEG-H s'ils existent, fichiers sans perte fournis par
>>"%README%" echo l'artiste sur SoundCloud, et la meilleure version stéréo disponible.
>>"%README%" echo Après téléchargement, le format affiché vient de FFprobe, jamais du titre.
>>"%README%" echo Une mention « Dolby Atmos » dans un titre n'est jamais prise pour argent comptant.
>>"%README%" echo Les versions « 8D » ou « binaural » sont des effets ajoutés par des tiers sur du
>>"%README%" echo stéréo : elles sont signalées comme déclarées et non vérifiables.
>>"%README%" echo.
>>"%README%" echo 5. VÉRIFICATIONS
>>"%README%" echo ----------------
>>"%README%" echo Chaque fichier est décodé en entier par FFmpeg avec contrôle des sommes de
>>"%README%" echo contrôle [CRC] : un fichier corrompu n'entre pas dans la bibliothèque.
>>"%README%" echo Limite : le WAV/PCM brut n'a pas de somme de contrôle, seule sa structure est vérifiée.
>>"%README%" echo Les doublons sont évités : un titre déjà présent dans un format équivalent ou
>>"%README%" echo meilleur n'est pas retéléchargé.
>>"%README%" echo.
>>"%README%" echo 6. LOT
>>"%README%" echo ------
>>"%README%" echo Éditez liens_a_telecharger.txt : une URL ou un titre par ligne, # pour commenter.
>>"%README%" echo Enregistrez le fichier en UTF-8.
>>"%README%" echo.
>>"%README%" echo 7. DENO [RUNTIME JAVASCRIPT]
>>"%README%" echo --------------------------
>>"%README%" echo Si Deno est installé, l'option --js-runtimes deno est activée automatiquement.
>>"%README%" echo Un runtime JavaScript externe est recommandé par yt-dlp pour YouTube.
>>"%README%" echo Détails : https://github.com/yt-dlp/yt-dlp/wiki/EJS
>>"%README%" echo.
>>"%README%" echo 8. DÉPANNAGE
>>"%README%" echo -------------
>>"%README%" echo   - Un téléchargement échoue : relancez le script pour mettre yt-dlp à jour.
>>"%README%" echo   - Forcer une réinstallation : supprimez les .exe du dossier bin.
>>"%README%" echo   - Auto-test du moteur : powershell -File Immersion.ps1 -SelfTest
>>"%README%" echo   - Titre avec accents mal reconnu : utilisez plutôt le lien du morceau.
>>"%README%" echo   - Aucun cookie ni compte n'est utilisé : les contenus privés, réservés aux
>>"%README%" echo     abonnés ou soumis à une restriction d'âge ne sont pas téléchargeables.
>>"%README%" echo.
>>"%README%" echo 9. DROITS D'AUTEUR
>>"%README%" echo ------------------
>>"%README%" echo Ne téléchargez que des contenus que vous avez le droit de copier, ou dont le
>>"%README%" echo téléchargement est autorisé par leur titulaire et par les conditions du service.
exit /b 0

rem ============================================================================
rem  RECHERCHE ETENDUE [ajout] : module independant Sources_Etendues.ps1
rem  Insertion additive : aucune ligne preexistante n'a ete modifiee.
rem ============================================================================
:ext_sources
if not exist "%SCRIPT_DIR%\Sources_Etendues.ps1" goto ext_absent
set "DENOARG="
if defined JSRT set "DENOARG=-Deno"
powershell -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT_DIR%\Sources_Etendues.ps1" -DataDir "%DATA_DIR%" -YtDlp "%YTDLP%" -FfDir "%FFDIR%" %DENOARG%
goto menu_principal

:ext_absent
echo.
echo  [!] Module introuvable : "%SCRIPT_DIR%\Sources_Etendues.ps1"
echo      Placez Sources_Etendues.ps1 à côté de ce script.
timeout /t 3 /nobreak >nul
goto menu_principal
