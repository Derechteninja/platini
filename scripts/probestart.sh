#!/usr/bin/env bash
# Startet den fertigen Download in GitHub Actions und wartet, bis die lokale API antwortet. Nicht für den eigenen Rechner gedacht.
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "Nur für GitHub Actions"; exit 1; }
mkdir -p probestart

# Ohne Token muss die API mit 401 ablehnen.
api_answers() { [ "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:47821/api/v1/profile || true)" = 401 ]; }

# Aufruf: check <platini-cli>. Löst ein Popup aus und prüft danach noch einmal, ob die App läuft.
check() {
  for _ in $(seq 60); do api_answers && break; sleep 1; done
  sleep 5
  "$1" unlock demo photo > /dev/null
  sleep 3
  api_answers || { echo "Platini antwortet nicht"; return 1; }
}

case "$RUNNER_OS" in
  Windows)
    MSYS_NO_PATHCONV=1 ./downloads/Platini-Windows-Setup.exe /S
    "$LOCALAPPDATA/Platini/platini.exe" > probestart/ausgabe.txt 2>&1 &
    check "$LOCALAPPDATA/Platini/platini-cli.exe"
    ;;
  Linux)
    # Das Skript ruft sich selbst im virtuellen Bildschirm auf, exportierte Funktionen kämen durch xvfb-run nicht durch.
    if [ "${1:-}" != im-bildschirm ]; then
      chmod +x downloads/Platini-Linux.AppImage
      APPIMAGE_EXTRACT_AND_RUN=1 xvfb-run -a -s "-screen 0 1280x900x24" dbus-run-session -- bash "$0" im-bildschirm
      exit
    fi
    ./downloads/Platini-Linux.AppImage > probestart/ausgabe.txt 2>&1 &
    code=0; check ./downloads/Platini-Linux.AppImage || code=1
    sqlite3 ~/.local/share/platini/platini.db "INSERT INTO pins SELECT 1, id FROM trophies WHERE slug = 'defeat_100'" || code=1
    sleep 3; api_answers || { echo "Absturz beim Mini-HUD"; code=1; }
    import -window root probestart/linux.png
    cat probestart/ausgabe.txt
    ! grep "GStreamer element" probestart/ausgabe.txt || { echo "Dem AppImage fehlt die Tonausgabe"; code=1; }
    exit $code
    ;;
  macOS)
    hdiutil attach downloads/Platini-macOS.dmg -mountpoint /tmp/platini-dmg -nobrowse
    cp -R /tmp/platini-dmg/Platini.app /Applications/
    codesign --verify --deep --strict /Applications/Platini.app
    lipo -archs /Applications/Platini.app/Contents/MacOS/platini
    open /Applications/Platini.app
    code=0; check /Applications/Platini.app/Contents/MacOS/platini-cli || code=1
    screencapture -x probestart/macos.png || true
    exit $code
    ;;
esac
