@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0"
set "NVF_REPORTS=0"
set "NVFOREVER_HOME=%~dp0ComparisonProfile"
if not exist "%NVFOREVER_HOME%" mkdir "%NVFOREVER_HOME%"
if not exist "%NVFOREVER_HOME%" exit /b 1
set "data=%~1"
if not defined data set /p "data=Paste your Fallout New Vegas Data folder path and press Enter: "
set "data=%data:"=%"
if exist "%data%\Data\FalloutNV.esm" set "data=%data%\Data"
if not exist "%data%\FalloutNV.esm" (
  echo Cannot find FalloutNV.esm in the selected folder.
  pause
  exit /b 1
)
:menu
echo.
echo [A] Physical lighting alone     [B] Physical lighting plus Vegas materials     [Q] Quit
choice /c ABQ /n
if errorlevel 3 exit /b 0
if errorlevel 2 goto vegas
set "fx=physical-pbr"
goto run
:vegas
set "fx=physical-pbr,vegas-materials"
:run
start "" /wait "%~dp0nvforever.exe" --data "%data%" --play --cell Goodsprings --hour 12 --still-sky --graphics-only "%fx%"
if errorlevel 1 echo Game exited with a nonzero status. Check ComparisonProfile.
goto menu
