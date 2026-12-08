#!/bin/sh
# Installa Mandelbrot Studio per l'utente corrente (nessun permesso di amministratore):
# il programma in ~/.local/bin, l'icona nel tema delle icone e la voce nel menu delle
# applicazioni. Va lanciato dalla cartella che contiene il programma e la cartella "assets".
set -e
cd "$(dirname "$0")"
ROOT="$(pwd)"
[ -f "$ROOT/mandelbrot-studio" ] || ROOT="$(cd ../.. && pwd)"
BIN="$HOME/.local/bin"
APPS="$HOME/.local/share/applications"
ICONS="$HOME/.local/share/icons/hicolor"

mkdir -p "$BIN" "$APPS"
install -m 755 "$ROOT/mandelbrot-studio" "$BIN/mandelbrot-studio"

for size in 16 24 32 48 64 128 256 512; do
    src="$ROOT/assets/icon-$size.png"
    [ -f "$src" ] || continue
    mkdir -p "$ICONS/${size}x${size}/apps"
    install -m 644 "$src" "$ICONS/${size}x${size}/apps/mandelbrot-studio.png"
done

sed "s|^Exec=.*|Exec=$BIN/mandelbrot-studio|" "$ROOT/assets/linux/mandelbrot-studio.desktop" \
    > "$APPS/mandelbrot-studio.desktop"
chmod 644 "$APPS/mandelbrot-studio.desktop"

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPS" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q "$ICONS" || true
echo "Mandelbrot Studio installato: lo trovi nel menu delle applicazioni."
