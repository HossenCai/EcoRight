@echo off
chcp 65001 >nul
REM EcoRight Mobile - Web启动脚本（Windows）
REM
REM 用法:
REM   start-web.bat                    - 默认启动
REM   start-web.bat 192.168.1.100       - 指定IP
REM   start-web.bat 192.168.1.100 8081  - 指定IP和端口

REM 配置
set DEFAULT_IP=192.168.1.100
set DEFAULT_PORT=8081

REM 使用传入参数或默认值
if "%~1"=="" (
    set HOST=%DEFAULT_IP%
) else (
    set HOST=%~1
)

if "%~2"=="" (
    set PORT=%DEFAULT_PORT%
) else (
    set PORT=%~2
)

echo ==========================================
echo EcoRight Mobile Web Server
echo ==========================================
echo.
echo 配置信息:
echo   服务器IP: %HOST%
echo   服务器端口: %PORT%
echo   后端API: http://192.168.1.100:3006
echo.
echo 访问地址:
echo   http://%HOST%:%PORT%
echo.
echo 局域网访问:
echo   http://%HOST%:%PORT%
echo.
echo ==========================================
echo.

REM 启动Expo
echo 正在启动 Expo 开发服务器...
echo.

npx expo start --web --host %HOST% --port %PORT%
