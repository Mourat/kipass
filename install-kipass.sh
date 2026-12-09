#!/bin/sh
# Install KiPass for the current user (no root needed).
# Put this script next to the downloaded "kipass-linux-x86_64" file and run:  sh install-kipass.sh
# Remove again with:  sh install-kipass.sh --remove
#
# Besides the program and its menu entry, on GNOME this sets up global auto-type:
# - the keyboard shortcut Ctrl+Alt+A runs "kipass --auto-type" (change it in Settings > Keyboard);
# - a small GNOME Shell extension tells KiPass the title of the active window, so it can pick
#   the matching entry. Wayland gives programs no other way to learn that title.
set -eu

BIN="$HOME/.local/bin/kipass"
DESKTOP="$HOME/.local/share/applications/org.kipass.KiPass.desktop"
EXT_UUID="kipass@kipass.org"
EXT_DIR="$HOME/.local/share/gnome-shell/extensions/kipass@kipass.org"
KEYS="org.gnome.settings-daemon.plugins.media-keys"
KB_PATH="/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/kipass-autotype/"
KB="$KEYS.custom-keybinding:$KB_PATH"

# Add to or remove from a GSettings string list without touching the other items.
gs_list() {
    python3 - "$@" <<'PY'
import ast, subprocess, sys
op, schema, key, item = sys.argv[1:]
cur = subprocess.run(["gsettings", "get", schema, key], capture_output=True, text=True, check=True).stdout.strip()
items = ast.literal_eval(cur[4:] if cur.startswith("@as ") else cur)
if op == "add" and item not in items:
    items.append(item)
elif op == "remove" and item in items:
    items.remove(item)
else:
    sys.exit(0)
subprocess.run(["gsettings", "set", schema, key, str(items)], check=True)
PY
}

# Messages follow the system language: Russian, French, or English for anything else.
case "${LANGUAGE:-${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}}" in
    ru*) UI=ru ;;
    fr*) UI=fr ;;
    *) UI=en ;;
esac
# say "English" "Russian" "French"
say() {
    case "$UI" in
        ru) printf '%s\n' "$2" ;;
        fr) printf '%s\n' "$3" ;;
        *) printf '%s\n' "$1" ;;
    esac
}

have_gnome() {
    command -v gsettings >/dev/null && command -v python3 >/dev/null && gsettings list-schemas | grep -qx "$KEYS"
}

if [ "${1:-}" = "--remove" ]; then
    rm -f "$BIN" "$DESKTOP"
    rm -rf "$HOME/.local/share/gnome-shell/extensions/kipass@kipass.org"
    if have_gnome; then
        gs_list remove "$KEYS" custom-keybindings "$KB_PATH"
        for k in name command binding; do gsettings reset "$KB" "$k"; done
        gs_list remove org.gnome.shell enabled-extensions "$EXT_UUID"
    fi
    say "KiPass has been removed. Your databases and settings (~/.config/kipass) were not touched." \
        "KiPass удалён. Ваши базы данных и настройки (~/.config/kipass) не тронуты." \
        "KiPass a été supprimé. Vos bases de données et réglages (~/.config/kipass) n'ont pas été modifiés."
    exit 0
fi

# Newest downloaded copy next to this script (a browser may add " (1)" to repeated downloads).
DIR=$(cd "$(dirname "$0")" && pwd)
SRC=$(ls -t "$DIR"/kipass-linux-x86_64* 2>/dev/null | head -n 1 || true)
if [ -z "$SRC" ]; then
    say "The file kipass-linux-x86_64 was not found next to this script ($DIR)." \
        "Не найден файл kipass-linux-x86_64 рядом с этим скриптом ($DIR)." \
        "Le fichier kipass-linux-x86_64 est introuvable à côté de ce script ($DIR)."
    say "Download it into the same folder and run this script again." \
        "Скачайте его в ту же папку и запустите снова." \
        "Téléchargez-le dans le même dossier et relancez ce script."
    exit 1
fi

mkdir -p "$(dirname "$BIN")" "$(dirname "$DESKTOP")"
install -m 755 "$SRC" "$BIN"

# The file name must match the program's application ID, so GNOME shows the right name
# in the menu and when it asks for the auto-type permission.
cat > "$DESKTOP" <<EOF
[Desktop Entry]
Type=Application
Name=KiPass
Comment=Password manager in the style of KeePass 2
Comment[ru]=Менеджер паролей в стиле KeePass 2
Comment[fr]=Gestionnaire de mots de passe dans le style de KeePass 2
Exec="$BIN" %f
Icon=dialog-password
Terminal=false
Categories=Utility;Security;
MimeType=application/x-keepass2;
StartupWMClass=org.kipass.KiPass
EOF
command -v update-desktop-database >/dev/null && update-desktop-database "$(dirname "$DESKTOP")" 2>/dev/null || true

say "Done: KiPass is installed ($BIN)." "Готово: KiPass установлен ($BIN)." "Terminé : KiPass est installé ($BIN)."

if have_gnome; then
    # Global auto-type shortcut; a shortcut the user changed is kept on reinstall.
    gs_list add "$KEYS" custom-keybindings "$KB_PATH"
    gsettings set "$KB" name "$(say "KiPass: auto-type" "KiPass: автонабор" "KiPass : saisie automatique")"
    # GVariant string literal: double quotes outside, shell quotes for the path inside.
    gsettings set "$KB" command "\"'$BIN' --auto-type\""
    if [ "$(gsettings get "$KB" binding)" = "''" ]; then
        gsettings set "$KB" binding "<Control><Alt>a"
    fi

    mkdir -p "$EXT_DIR"
    cat > "$EXT_DIR/metadata.json" <<'EOF'
{
  "uuid": "kipass@kipass.org",
  "name": "KiPass window title",
  "description": "Tells KiPass the title of the active window, so global auto-type can pick the matching entry.",
  "shell-version": ["45", "46", "47", "48", "49", "50", "51"]
}
EOF
    cat > "$EXT_DIR/extension.js" <<'EOF'
// Answers KiPass's D-Bus question "what is the title of the focused window?".
import Gio from 'gi://Gio';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const IFACE = `<node>
  <interface name="org.kipass.WindowInfo">
    <method name="FocusedTitle"><arg type="s" direction="out" name="title"/></method>
  </interface>
</node>`;

export default class KiPassWindowInfo extends Extension {
    enable() {
        this._dbus = Gio.DBusExportedObject.wrapJSObject(IFACE, this);
        this._dbus.export(Gio.DBus.session, '/org/kipass/WindowInfo');
    }

    disable() {
        this._dbus?.unexport();
        this._dbus = null;
    }

    FocusedTitle() {
        return global.display.focus_window?.get_title() ?? '';
    }
}
EOF
    gs_list add org.gnome.shell enabled-extensions "$EXT_UUID"
    NEED_RELOGIN=1

    echo
    say "Global auto-type: press Ctrl+Alt+A in any window and KiPass types the matching entry." \
        "Глобальный автонабор: в любом окне нажмите Ctrl+Alt+A — KiPass введёт подходящую запись." \
        "Saisie automatique globale : appuyez sur Ctrl+Alt+A dans n'importe quelle fenêtre, KiPass saisit l'entrée correspondante."
    say "To change the key: Settings → Keyboard → Keyboard Shortcuts → Custom Shortcuts." \
        "Клавишу можно сменить: Настройки → Клавиатура → Сочетания клавиш → Дополнительные сочетания." \
        "Pour changer la touche : Paramètres → Clavier → Raccourcis clavier → Raccourcis personnalisés."
    if [ "$(gsettings get org.gnome.shell disable-user-extensions 2>/dev/null)" = "true" ]; then
        say "GNOME extensions are turned off now. Turn them on in the Extensions app." \
            "Расширения в GNOME сейчас выключены. Включите их в приложении «Расширения»." \
            "Les extensions GNOME sont désactivées. Activez-les dans l'application Extensions."
    fi
fi

if ! ldconfig -p 2>/dev/null | grep -q 'libgtk-4\.so\.1'; then
    echo
    say "The GTK 4 library is missing. Install it with this command:" \
        "Не хватает библиотеки GTK 4. Установите её командой:" \
        "La bibliothèque GTK 4 manque. Installez-la avec cette commande :"
    echo "    sudo apt install libgtk-4-1"
fi
say "Start KiPass from the applications menu (search for \"KiPass\")." \
    "Запускайте KiPass из меню приложений (кнопка «Приложения», поиск «KiPass»)." \
    "Lancez KiPass depuis le menu des applications (recherchez « KiPass »)."

# GNOME loads new extensions only at login; make this impossible to miss.
if [ "${NEED_RELOGIN:-}" = 1 ]; then
    if [ -t 1 ]; then ON=$(printf '\033[1;91m'); OFF=$(printf '\033[0m'); else ON=; OFF=; fi
    LINE="════════════════════════════════════════════════════════"
    printf '\n%s%s\n\n' "$ON" "$LINE"
    say "   IMPORTANT:  LOG OUT AND LOG IN AGAIN!" \
        "   ВАЖНО:  ВЫЙДИТЕ ИЗ СИСТЕМЫ И ВОЙДИТЕ СНОВА!" \
        "   IMPORTANT :  DÉCONNECTEZ-VOUS PUIS RECONNECTEZ-VOUS !"
    echo
    say "   Menu in the top right corner → power button → Log Out." \
        "   Меню в правом верхнем углу → кнопка питания → «Выйти»." \
        "   Menu en haut à droite → bouton d'alimentation → Se déconnecter."
    say "   Without this, the Ctrl+Alt+A hotkey cannot tell" \
        "   Без этого горячая клавиша Ctrl+Alt+A не узнает," \
        "   Sans cela, le raccourci Ctrl+Alt+A ne peut pas savoir"
    say "   which window you are in." \
        "   в каком окне вы находитесь." \
        "   dans quelle fenêtre vous êtes."
    printf '\n%s%s\n' "$LINE" "$OFF"
fi
