@echo off
rem Opens the launcher so that the game it starts also writes to its log, every 10 seconds,
rem how long each of its parts took. Put this file beside nvforever-launcher.exe, close the
rem launcher first, start this and press Play. Play a few minutes where the game runs badly,
rem leave it, and take the newest log from Documents\My Games\NVForever\logs.
rem Nothing is sent by itself, and the next start without this file measures nothing.
rem The measuring build tells every system's time apart; the usual one tells the graphics
rem card's passes and the physics.
setlocal
if not exist "%~dp0nvforever-launcher.exe" (
  echo nvforever-launcher.exe is not in this folder. Put this file beside it.
  pause
  exit /b 1
)
set "NVF_REPORTS=0"
set "NVF_PLAY_TEST_PROFILE=10"
set "NVF_PLAY_TEST_PROFILE_ENCODERS=1"
set "NVF_PLAY_TEST_PROFILE_COUNTS=1"
set "NVF_SCRIPT_PROFILE=1"
start "" "%~dp0nvforever-launcher.exe"
