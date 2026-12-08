#!/bin/sh
# Crea "Mandelbrot Studio.app" (con l'icona) dal programma compilato. Va eseguito su macOS,
# dalla cartella del progetto:  sh assets/macos/crea-app.sh [percorso del programma]
set -e
EXE="${1:-target/release/mandelbrot-studio}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
APP="Mandelbrot Studio.app"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$EXE" "$APP/Contents/MacOS/mandelbrot-studio"
sed "s/@VERSION@/$VERSION/g" assets/macos/Info.plist > "$APP/Contents/Info.plist"

# AppIcon.icns from the PNG icons.
SET="$(mktemp -d)/AppIcon.iconset"
mkdir -p "$SET"
for s in 16 32 128 256 512; do
    cp "assets/icon-$s.png" "$SET/icon_${s}x${s}.png"
    d=$((s * 2))
    cp "assets/icon-$d.png" "$SET/icon_${s}x${s}@2x.png" 2>/dev/null \
        || sips -z $d $d "assets/icon-512.png" --out "$SET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$SET" -o "$APP/Contents/Resources/AppIcon.icns"
echo "Creato $APP"
