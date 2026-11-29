@echo off
for /f "tokens=2 delims=:" %%C in ('chcp') do set "OLDCP=%%C"
chcp 65001 >nul
setlocal EnableExtensions DisableDelayedExpansion
if defined OLDCP set "OLDCP=%OLDCP: =%"
title Recherche étendue - sources complémentaires

rem ============================================================================
rem  RECHERCHE_ETENDUE.BAT  -  lanceur DIRECT du module Sources_Etendues.ps1
rem  Fichier independant : il ne modifie ni ne remplace aucun fichier existant.
rem  Il reutilise les composants deja installes par telechargeur-complet.bat
rem  [yt-dlp, FFmpeg dans Telechargeur_Data\bin] et le meme dossier de travail.
rem  A enregistrer en UTF-8 SANS BOM, avec des fins de ligne CRLF.
rem ============================================================================

set "SCRIPT_DIR=%~dp0"
if "%SCRIPT_DIR:~-1%"=="\" set "SCRIPT_DIR=%SCRIPT_DIR:~0,-1%"
cd /d "%SCRIPT_DIR%"

set "DATA_DIR=%SCRIPT_DIR%\Telechargeur_Data"
set "BIN_DIR=%DATA_DIR%\bin"
set "MODULE=%SCRIPT_DIR%\Sources_Etendues.ps1"
set "MOTEUR=%SCRIPT_DIR%\Immersion.ps1"

if not exist "%MODULE%" goto module_absent
if not exist "%MOTEUR%" goto moteur_absent

set "YTDLP="
if exist "%BIN_DIR%\yt-dlp.exe" set "YTDLP=%BIN_DIR%\yt-dlp.exe"
if not defined YTDLP for /f "delims=" %%P in ('where yt-dlp.exe 2^>nul') do if not defined YTDLP set "YTDLP=%%P"
if not defined YTDLP goto composants_absents

set "FFDIR="
set "CAND=%BIN_DIR%"
call :test_cand
if defined FFDIR goto ff_ok
for /f "delims=" %%P in ('where ffmpeg.exe 2^>nul') do if not defined FFDIR set "CAND=%%~dpP" & call :test_cand
if not defined FFDIR goto composants_absents

:ff_ok
set "DENOARG="
where deno >nul 2>&1
if not errorlevel 1 set "DENOARG=-Deno"
powershell -NoProfile -ExecutionPolicy Bypass -File "%MODULE%" -DataDir "%DATA_DIR%" -YtDlp "%YTDLP%" -FfDir "%FFDIR%" %DENOARG%
set "PSRC=%ERRORLEVEL%"
if "%PSRC%"=="0" goto quitter
echo.
echo  [!] Le module s'est arrêté de façon inattendue [code %PSRC%].
goto fin_erreur

:module_absent
echo.
echo  [ERREUR] Module introuvable : "%MODULE%"
echo           Placez Sources_Etendues.ps1 à côté de ce script.
goto fin_erreur

:moteur_absent
echo.
echo  [ERREUR] Moteur introuvable : "%MOTEUR%"
echo           Le module réutilise Immersion.ps1 [laissé strictement inchangé].
goto fin_erreur

:composants_absents
echo.
echo  [ERREUR] yt-dlp ou FFmpeg introuvable.
echo           Lancez d'abord telechargeur-complet.bat : il installe les composants.
goto fin_erreur

:fin_erreur
echo.
pause
goto quitter

:quitter
if defined OLDCP chcp %OLDCP% >nul 2>&1
endlocal
exit /b 0

rem --- Teste le dossier CAND : ffmpeg.exe ET ffprobe.exe presents -> FFDIR ---
:test_cand
if "%CAND:~-1%"=="\" set "CAND=%CAND:~0,-1%"
if exist "%CAND%\ffmpeg.exe" if exist "%CAND%\ffprobe.exe" set "FFDIR=%CAND%"
exit /b 0
