# Build the enforcer, start FastAPI, then the Tauri UI.
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

python "$root\scripts\make_icons.py"
cargo build -p ysnc-enforcer

$backend = Join-Path $root "backend"
Start-Process powershell -ArgumentList @(
    "-NoExit",
    "-Command",
    "Set-Location '$backend'; if (Test-Path .venv\Scripts\Activate.ps1) { . .venv\Scripts\Activate.ps1 }; python -m uvicorn app.main:app --host 127.0.0.1 --port 8787"
)

Set-Location (Join-Path $root "desktop")
if (-not (Test-Path node_modules)) { npm install }
npm run tauri dev
