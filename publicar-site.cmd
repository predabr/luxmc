@echo off
title Luxmc - Publicar site (Owner + Chat de Voz)
cd /d "%~dp0"
call npx.cmd -y pnpm@10.30.3 deploy:website
echo.
echo ================================================
echo Se o navegador pediu autorizacao do Cloudflare,
echo clique em "Allow" / "Permitir" para publicar.
echo ================================================
echo.
pause
