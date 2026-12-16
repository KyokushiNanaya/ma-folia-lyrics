#!/bin/sh
# Installs the bundled Pi build under ~/.local/share/folia and registers it at desktop login.

set -eu

if [ "$(id -u)" -eq 0 ]; then
    printf '%s\n' 'Run this as the desktop user (for example pi), without sudo.' >&2
    exit 1
fi

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
bundle_dir=$(CDPATH= cd -- "$script_dir/.." && pwd)
data_home=${XDG_DATA_HOME:-$HOME/.local/share}
config_home=${XDG_CONFIG_HOME:-$HOME/.config}
app_home=$data_home/folia
config_dir=$config_home/folia
config=$config_dir/config.toml
autostart_dir=$config_home/autostart
desktop_file=$autostart_dir/ma-folia-lyrics.desktop

if [ ! -f "$script_dir/start-folia.sh" ]; then
    printf 'Cannot find %s/start-folia.sh.\n' "$script_dir" >&2
    exit 1
fi

mkdir -p "$app_home/assets" "$config_dir" "$autostart_dir" "${XDG_STATE_HOME:-$HOME/.local/state}/folia"
if [ -f "$bundle_dir/folia" ] && [ -d "$bundle_dir/assets/nebbia" ]; then
    install -m 755 "$bundle_dir/folia" "$app_home/folia"
    cp -R "$bundle_dir/assets/." "$app_home/assets/"
elif [ -x "$app_home/folia" ] && [ -d "$app_home/assets/nebbia" ]; then
    printf 'Using the existing installation in %s\n' "$app_home"
else
    printf 'Cannot find the bundled folia executable and assets, or an existing installation in %s.\n' "$app_home" >&2
    printf 'Run this from the extracted release bundle or after installing a native build there.\n' >&2
    exit 1
fi
install -m 755 "$script_dir/start-folia.sh" "$app_home/start-folia.sh"

if [ ! -f "$config" ]; then
    install -m 644 "$bundle_dir/config/folia.example.toml" "$config"
    printf 'Created %s.\n' "$config"
    printf 'Edit server_url, player_id and token_file, save the token, then run this installer again.\n'
    exit 0
fi

printf '%s\n' \
    '[Desktop Entry]' \
    'Type=Application' \
    'Name=ma-folia-lyrics' \
    'Comment=Music Assistant synchronized lyric display' \
    "Exec=\"$app_home/start-folia.sh\"" \
    'Terminal=false' \
    'NoDisplay=true' \
    'X-GNOME-Autostart-enabled=true' >"$desktop_file"
chmod 644 "$desktop_file"

printf 'Installed ma-folia-lyrics in %s\n' "$app_home"
printf 'Registered desktop-login autostart in %s\n' "$desktop_file"
printf 'Start it now with: %s/start-folia.sh\n' "$app_home"
printf 'It will start automatically after the graphical desktop logs in.\n'
printf 'Runtime log: %s\n' "${XDG_STATE_HOME:-$HOME/.local/state}/folia/autostart.log"
