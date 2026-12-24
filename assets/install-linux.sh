#!/bin/sh
# Installs Boni for the current user: program, menu entry and icons.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
bin="$HOME/.local/bin"; apps="$HOME/.local/share/applications"; icons="$HOME/.local/share/icons/hicolor"
mkdir -p "$bin" "$apps"
install -m 755 "$here/boni" "$bin/boni"
for s in 16 24 32 48 64 128 256 512; do
  mkdir -p "$icons/${s}x${s}/apps"
  cp "$here/icons/boni-$s.png" "$icons/${s}x${s}/apps/boni.png"
done
mkdir -p "$icons/scalable/apps"
cp "$here/icons/boni.svg" "$icons/scalable/apps/boni.svg"
# Escape the executable for both the desktop entry value and its quoted Exec argument.
BONI_DESKTOP_EXE="$bin/boni" awk '
  /^Exec=/ {
    exe = ENVIRON["BONI_DESKTOP_EXE"]
    printf "Exec=\""
    for (i = 1; i <= length(exe); i++) {
      c = substr(exe, i, 1)
      if (c == "\\") printf "\\\\\\\\"
      else if (c == "\"" || c == "$" || c == "`") printf "\\\\%s", c
      else if (c == "%") printf "%%%%"
      else if (c == "\n") printf "\\n"
      else if (c == "\r") printf "\\r"
      else if (c == "\t") printf "\\t"
      else printf "%s", c
    }
    print "\" %F"
    next
  }
  { print }
' "$here/boni.desktop" > "$apps/boni.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q "$icons" || true
echo "Installed. Start it from the application menu (Boni) or run: $bin/boni"
