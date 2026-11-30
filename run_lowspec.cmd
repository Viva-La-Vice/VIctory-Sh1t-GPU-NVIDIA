@echo off
:: Low-spec VIctory launch script for GTX 1060 6 GB / T1000 4 GB
:: Clears launcher DLL cache, sets low-spec switches, runs Series S at 720p

setlocal

:: Clear cached DLLs (launcher caches victory-gpu.dll)
if exist "%LOCALAPPDATA%\victory\cache\images\" (
    del /q "%LOCALAPPDATA%\victory\cache\images\*.dll" 2>nul
)

:: Low-spec switches
set VICTORY_INPLACE=2
set VICTORY_INDIRECT_MERGE=1
set VICTORY_INDIRECT_BATCH=2
set VICTORY_GPU_DETILE=1
set VICTORY_LEVELS_ON_DEMAND=1
set VICTORY_SHARED_HEAP=1
set VICTORY_TEXTURE_EVICT=1
set VICTORY_TEXTURE_SOFT_MB=2600
set VICTORY_THIN_ALL=1
set VICTORY_VRAM_LEDGER=1
set VICTORY_ASYNC_COMPUTE=1
set VICTORY_SHADER_MODEL=61
set VICTORY_RESIDENCY_PRIORITY=1
set VICTORY_SERIES_S=1
set VICTORY_RES=720
set VICTORY_DLSS=0
set VICTORY_FRAMEGEN=0
set VICTORY_RAYTRACING=0
set VICTORY_FPS_LINE=1
set VICTORY_FRAME_INTERVAL_US=33333

:: Run with Series S profile, 720p internal / 1080p output
echo Starting VIctory low-spec (Series S, 720p internal)...
echo VRAM ledger will print every 10s to %LOCALAPPDATA%\victory\logs\
echo.

"%~dp0victory.exe" --series-s --res 720to1080 %*

endlocal