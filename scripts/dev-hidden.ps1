# Runs `tauri dev` without a visible window, for driving the app through the WebView2 DevTools
# protocol (http://127.0.0.1:9222/json) while someone else uses the machine.
#  - window stays hidden and off the taskbar (QUESTKEEP_HIDDEN=1, debug builds only)
#  - background throttling disabled so the hidden page keeps rendering
#  - this shell and everything it starts (cargo, rustc, node, the app) run at below-normal priority
#    with a limited number of parallel build jobs
param(
  [int]$Port = 9222,
  # The page server of this instance; the user's own `pnpm dev` keeps 1420.
  [int]$VitePort = 1421,
  [int]$Jobs = [Math]::Max(1, [Math]::Floor([Environment]::ProcessorCount / 3)),
  [switch]$Portable,
  # Demo data for screenshots (see docs/screenshots.md): implies -Portable; sign-ins stay in
  # memory, so no keyring account shows.
  [switch]$Demo,
  # Shows the window and the tray icon like a normal start, for a person to take screenshots that
  # need them (tray popup, native menus). Only when asked: the default must never take focus.
  [switch]$Visible,
  # Arguments for the app itself, e.g. -AppArgs "--show","<game id>" to test links and --start.
  [string[]]$AppArgs = @()
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if ($Demo) {
  $Portable = $true
  $env:QUESTKEEP_DEMO = "1"
}

(Get-Process -Id $PID).PriorityClass = "BelowNormal"
$env:CARGO_BUILD_JOBS = "$Jobs"
if (-not $Visible) { $env:QUESTKEEP_HIDDEN = "1" }
# Own build folder, so this never touches (or waits for) the user's dev build in target\debug, and
# its portable library is target\hidden\debug\data, never the user's.
$env:CARGO_TARGET_DIR = Join-Path $root "target\hidden"
# Own WebView2 profile: a running installed Questkeep uses the default one with different browser
# arguments, and WebView2 refuses to share a profile across differing arguments (0x8007139F).
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $root "target\hidden\webview2"
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = @(
  "--remote-debugging-port=$Port",
  "--disable-background-timer-throttling",
  "--disable-renderer-backgrounding",
  "--disable-backgrounding-occluded-windows"
) -join " "

# Optional throwaway data dir under target\hidden\debug\data instead of the real library.
$marker = Join-Path $root "target\hidden\debug\portable.txt"
if ($Portable) {
  New-Item -ItemType Directory -Force (Split-Path $marker) | Out-Null
  New-Item -ItemType File -Force $marker | Out-Null
} elseif (Test-Path $marker) {
  Remove-Item $marker
}

Push-Location $root
try {
  # Present the version the pending changesets will release (see scripts/dev.mjs).
  if (-not $env:QUESTKEEP_APP_VERSION) {
    $env:QUESTKEEP_APP_VERSION = (pnpm --silent changeset dev-version).Trim()
  }
  Write-Host "Dev build presents version $env:QUESTKEEP_APP_VERSION"
  $conf = "{`"build`":{`"devUrl`":`"http://localhost:$VitePort`",`"beforeDevCommand`":`"pnpm --dir ui dev --port $VitePort --bypass-lock`"}}"
  if ($AppArgs.Count -gt 0) { pnpm tauri dev --config $conf -- -- @AppArgs } else { pnpm tauri dev --config $conf }
} finally {
  Pop-Location
}
