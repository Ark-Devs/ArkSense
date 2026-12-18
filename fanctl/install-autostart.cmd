@echo off
:: Starts fanctl-tray.exe at log-on with admin rights, via Task Scheduler.
:: Right-click this file and choose "Run as administrator".
schtasks /create /tn "fanctl tray" /tr "\"%~dp0fanctl-tray.exe\"" /sc onlogon /rl highest /f
if %errorlevel%==0 (echo Done. fanctl-tray will start when you log on.) else (echo Failed. Did you run this as administrator?)
pause
