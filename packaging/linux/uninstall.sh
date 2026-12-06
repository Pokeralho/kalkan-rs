#!/usr/bin/env bash
# Remove o Kalkan-RS do usuário atual. Mantém config.toml e temas, a menos que use --purge.
set -euo pipefail
DEST="${XDG_DATA_HOME:-$HOME/.local/share}/kalkan-rs"
rm -f "$HOME/.local/bin/kalkan-rs" "$HOME/.local/bin/kalkan-studio"
rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/applications/kalkan-rs.desktop" "${XDG_DATA_HOME:-$HOME/.local/share}/applications/kalkan-studio.desktop"
rm -f "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/kalkan-rs.desktop"
if [ "${1:-}" = "--purge" ]; then rm -rf "$DEST"; else rm -f "$DEST/kalkan-rs" "$DEST/kalkan-studio"; fi
if [ -f /etc/udev/rules.d/70-kalkan-rs.rules ]; then
  echo "Para remover a regra udev: sudo rm /etc/udev/rules.d/70-kalkan-rs.rules"
fi
echo "Removido."
