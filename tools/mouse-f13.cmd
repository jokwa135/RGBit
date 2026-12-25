@echo off
setlocal
set "RGBIT_F13_TOOLS=%~dp0"
set "RGBIT_F13_ACTION=%~1"
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; $action=$env:RGBIT_F13_ACTION; if ([string]::IsNullOrEmpty($action)) { $action='apply' }; if ($action -notin @('inspect','apply','undo')) { throw 'Usage: mouse-f13.cmd inspect|apply|undo' }; $executable=Join-Path $env:RGBIT_F13_TOOLS '..\target\release\rgbit.exe'; if (-not (Test-Path -LiteralPath $executable)) { throw 'Build RGBit with cargo build --workspace --release first.' }; $executable=(Resolve-Path -LiteralPath $executable).Path; $resultPath=Join-Path (Split-Path -Parent $executable) 'gladius-thumb-f13-result.txt'; $started=[DateTime]::UtcNow; $process=Start-Process -FilePath $executable -ArgumentList @('--mouse-thumb-f13',$action) -WindowStyle Hidden -Wait -PassThru; if (-not (Test-Path -LiteralPath $resultPath)) { throw 'RGBit did not write a result.' }; if ((Get-Item -LiteralPath $resultPath).LastWriteTimeUtc -lt $started) { throw 'RGBit did not write a fresh result.' }; Get-Content -LiteralPath $resultPath -Encoding utf8; exit $process.ExitCode"
exit /b %ERRORLEVEL%
