#!/bin/sh
# Install KiPass for the current user (no root needed).
# Put this script next to the downloaded "kipass-linux-x86_64" file and run:  sh install-kipass.sh
# Remove again with:  sh install-kipass.sh --remove
set -eu

BIN="$HOME/.local/bin/kipass"
DESKTOP="$HOME/.local/share/applications/org.kipass.KiPass.desktop"

if [ "${1:-}" = "--remove" ]; then
    rm -f "$BIN" "$DESKTOP"
    echo "KiPass удалён. Ваши базы данных и настройки (~/.config/kipass) не тронуты."
    exit 0
fi

# Newest downloaded copy next to this script (a browser may add " (1)" to repeated downloads).
DIR=$(cd "$(dirname "$0")" && pwd)
SRC=$(ls -t "$DIR"/kipass-linux-x86_64* 2>/dev/null | head -n 1 || true)
if [ -z "$SRC" ]; then
    echo "Не найден файл kipass-linux-x86_64 рядом с этим скриптом ($DIR)."
    echo "Скачайте его в ту же папку и запустите снова."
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
Comment=Менеджер паролей в стиле KeePass 2
Exec="$BIN" %f
Icon=dialog-password
Terminal=false
Categories=Utility;Security;
MimeType=application/x-keepass2;
StartupWMClass=org.kipass.KiPass
EOF
command -v update-desktop-database >/dev/null && update-desktop-database "$(dirname "$DESKTOP")" 2>/dev/null || true

echo "Готово: KiPass установлен ($BIN)."
if ! ldconfig -p 2>/dev/null | grep -q 'libgtk-4\.so\.1'; then
    echo
    echo "Не хватает библиотеки GTK 4. Установите её командой:"
    echo "    sudo apt install libgtk-4-1"
fi
echo "Запускайте KiPass из меню приложений (кнопка «Приложения», поиск «KiPass»)."
