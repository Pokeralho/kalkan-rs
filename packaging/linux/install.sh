#!/usr/bin/env bash
# Instala o Kalkan-RS para o usuário atual (sem root), exceto a regra udev,
# que precisa de sudo uma única vez para liberar o acesso ao display.
#   ./install.sh            instala em ~/.local/share/kalkan-rs
#   ./install.sh --no-udev  pula a regra udev
set -euo pipefail
SRC="$(cd "$(dirname "$0")" && pwd)"
DEST="${XDG_DATA_HOME:-$HOME/.local/share}/kalkan-rs"
BIN="$HOME/.local/bin"
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"

echo "Instalando em $DEST"
mkdir -p "$DEST" "$BIN" "$APPS"
# Preserva config.toml e temas editados por você.
for f in kalkan-rs kalkan-studio; do
  [ -f "$SRC/$f" ] && install -m755 "$SRC/$f" "$DEST/$f"
done
cp -rn "$SRC/assets" "$DEST/" 2>/dev/null || cp -r "$SRC/assets" "$DEST/"
install -m644 "$SRC/config.example.toml" "$DEST/config.example.toml"
for f in README.md README.pt-BR.md LICENSE CHANGELOG.md; do [ -f "$SRC/$f" ] && install -m644 "$SRC/$f" "$DEST/$f"; done
[ -f "$SRC/kalkan-rs.png" ] && install -m644 "$SRC/kalkan-rs.png" "$DEST/kalkan-rs.png"
ln -sf "$DEST/kalkan-rs" "$BIN/kalkan-rs"
[ -f "$DEST/kalkan-studio" ] && ln -sf "$DEST/kalkan-studio" "$BIN/kalkan-studio"
for d in kalkan-rs kalkan-studio; do
  [ -f "$SRC/$d.desktop" ] || continue
  [ "$d" = kalkan-studio ] && [ ! -f "$DEST/kalkan-studio" ] && continue
  sed -e "s|@BIN@|$DEST|g" -e "s|@SHARE@|$DEST|g" "$SRC/$d.desktop" > "$APPS/$d.desktop"
done

if [ "${1:-}" != "--no-udev" ]; then
  if [ ! -f /etc/udev/rules.d/70-kalkan-rs.rules ] || ! cmp -s "$SRC/70-kalkan-rs.rules" /etc/udev/rules.d/70-kalkan-rs.rules; then
    echo "Instalando a regra udev (pede sua senha do sudo)…"
    sudo rm -f /etc/udev/rules.d/99-kalkan-rs.rules
    sudo install -m644 "$SRC/70-kalkan-rs.rules" /etc/udev/rules.d/70-kalkan-rs.rules
    sudo udevadm control --reload-rules
    sudo udevadm trigger --subsystem-match=tty --action=change
  fi
fi

echo
echo "Pronto. Rode: kalkan-rs   (ícone na bandeja; feche outros programas que usem o display)"
echo "Iniciar com o sistema: kalkan-rs --autostart on"
