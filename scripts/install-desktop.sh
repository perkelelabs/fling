#!/usr/bin/env bash
set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# 1. Desktop entry
mkdir -p "${HOME}/.local/share/applications"
sed "s|^Exec=.*|Exec=${HOME}/.local/bin/fling %F|" \
   "${PROJECT_DIR}/data/com.perkelelabs.Fling.desktop" \
   > "${HOME}/.local/share/applications/com.perkelelabs.Fling.desktop"
update-desktop-database "${HOME}/.local/share/applications" 2>/dev/null || true

# 2. GNOME Shell extension
EXT_DIR="${HOME}/.local/share/gnome-shell/extensions/fling@perkelelabs.com"
mkdir -p "$EXT_DIR"
cp "${PROJECT_DIR}/gnome/fling@perkelelabs.com/metadata.json" "$EXT_DIR/"
cp "${PROJECT_DIR}/gnome/fling@perkelelabs.com/extension.js" "$EXT_DIR/"
gnome-extensions enable fling@perkelelabs.com 2>/dev/null || true

# 3. Nautilus right-click script
NAUTILUS_SCRIPTS="${HOME}/.local/share/nautilus/scripts"
mkdir -p "$NAUTILUS_SCRIPTS"
cat > "${NAUTILUS_SCRIPTS}/Share (Fling)" <<EOF
#!/usr/bin/env bash
set -euo pipefail
if [ -n "\${NAUTILUS_SCRIPT_SELECTED_FILE_PATHS:-}" ]; then
    mapfile -t files <<< "\$NAUTILUS_SCRIPT_SELECTED_FILE_PATHS"
    args=()
    for f in "\${files[@]}"; do
        [ -n "\$f" ] && args+=("\$f")
    done
    exec "${HOME}/.local/bin/fling" "\${args[@]}"
else
    exec "${HOME}/.local/bin/fling" "\$@"
fi
EOF
chmod +x "${NAUTILUS_SCRIPTS}/Share (Fling)"

# 4. GNOME custom keybinding (<Control><Alt>s, also triggered by Cmd+Opt+S via lnxmac)
KB_PATH="/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/fling/"
CURRENT="$(gsettings get org.gnome.settings-daemon.plugins.media-keys custom-keybindings)"
if [[ "$CURRENT" != *"$KB_PATH"* ]]; then
    if [[ "$CURRENT" == "@as []" || "$CURRENT" == "[]" ]]; then
        UPDATED="['${KB_PATH}']"
    else
        UPDATED="${CURRENT%]}, '${KB_PATH}']"
    fi
    gsettings set org.gnome.settings-daemon.plugins.media-keys custom-keybindings "$UPDATED"
fi

SCHEMA="org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:${KB_PATH}"
gsettings set "$SCHEMA" name "Fling: Share active file"
gsettings set "$SCHEMA" command "${HOME}/.local/bin/fling"
gsettings set "$SCHEMA" binding "<Control><Alt>s"

echo "Desktop integration installed (shortcut: Ctrl+Alt+S / Cmd+Opt+S)."
