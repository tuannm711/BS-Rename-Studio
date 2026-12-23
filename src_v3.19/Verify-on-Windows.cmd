@echo off
setlocal
cd /d "%~dp0"
echo Smart Rename Studio - Windows build and test evidence
where pwsh >nul 2>nul
if errorlevel 1 (
  echo [BLOCKED] PowerShell 7 is not installed or not on PATH.
  echo Install PowerShell 7, .NET 10 SDK and Python 3, then run this file again.
  exit /b 2
)
where python >nul 2>nul
if errorlevel 1 (
  echo [BLOCKED] Python 3 not found on PATH.
  exit /b 2
)
pwsh -NoProfile -File ".\build\scripts\verify-current-windows.ps1"
set "VERIFY_CODE=%ERRORLEVEL%"
python ".\build\scripts\package_windows_evidence.py" --root "." --output "SmartRename_Windows_Verification_Evidence.zip"
set "PACKAGE_CODE=%ERRORLEVEL%"
echo.
if not "%PACKAGE_CODE%"=="0" (
  echo [FAILED] Evidence collection failed. Inspect build\verification\M0-M5.
  exit /b 2
)
if not "%VERIFY_CODE%"=="0" (
  echo [BLOCKED] Build or tests did not pass. No file rename was attempted.
  echo Share the verification evidence ZIP after reviewing its logs.
  exit /b 1
)
echo [BUILD TESTS PASS] See the evidence ZIP. WPF/manual safety acceptance is still required.
exit /b 0
