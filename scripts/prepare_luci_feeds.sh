#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-only
set -eu
P=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
TREE=${1:-$P/sources/openwrt}
TREE=$(realpath "$TREE")
copy_if_changed() {
    if [ ! -e "$2" ] || ! cmp -s "$1" "$2"; then
        cp "$1" "$2"
    fi
}
# Existing build trees retain .config; select the new default there as well.
if ! grep -qxF 'CONFIG_PACKAGE_luci-theme-argon=y' "$TREE/.config" ||
    ! grep -qxF 'CONFIG_PACKAGE_luci-i18n-argon-config-zh-cn=y' "$TREE/.config" ||
    ! grep -qxF 'CONFIG_LUCI_LANG_zh_Hans=y' "$TREE/.config"; then
    CONFIG_NEW="$TREE/.config.lucifeeds"
    cp "$TREE/.config" "$CONFIG_NEW"
    sed -i '/^CONFIG_PACKAGE_luci-theme-argon=/d; /^# CONFIG_PACKAGE_luci-theme-argon is not set$/d; /^CONFIG_PACKAGE_luci-i18n-argon-config-zh-cn=/d; /^# CONFIG_PACKAGE_luci-i18n-argon-config-zh-cn is not set$/d' "$CONFIG_NEW"
    printf '%s\n' 'CONFIG_PACKAGE_luci-theme-argon=y' 'CONFIG_PACKAGE_luci-i18n-argon-config-zh-cn=y' >> "$CONFIG_NEW"
    # Each LuCI app owns its translation catalog; base and theme catalogs do not cover it.
    sed -i '/^CONFIG_LUCI_LANG_zh_Hans=/d; /^# CONFIG_LUCI_LANG_zh_Hans is not set$/d' "$CONFIG_NEW"
    printf '%s\n' 'CONFIG_LUCI_LANG_zh_Hans=y' >> "$CONFIG_NEW"
    if ! cmp -s "$TREE/.config" "$CONFIG_NEW"; then
        mv "$CONFIG_NEW" "$TREE/.config"
    else
        rm -f "$CONFIG_NEW"
    fi
fi
PACKAGES=$(sed -n 's/^CONFIG_PACKAGE_\([^=]*\)=[ym]$/\1/p' "$TREE/.config")
copy_if_changed "$P/configs/feeds.conf" "$TREE/feeds.conf"
cd "$TREE"
if [ -n "${TYFZA1_PROXY:-}" ]; then
    export http_proxy=$TYFZA1_PROXY https_proxy=$TYFZA1_PROXY
fi
# Argon is a single-package repository, not a feed containing package folders.
# Its directory must also be named luci-theme-argon for luci.mk to name the package.
ARGON="$TREE/feeds/luci-theme-argon"
set -- $(python3 -c 'import json,sys; s=json.load(open(sys.argv[1]))["luci_theme_argon"]; print(s["url"],s["commit"])' "$P/port/sources.lock.json")
mkdir -p "$TREE/feeds" "$TREE/package"
if [ ! -d "$ARGON/.git" ]; then
    git init "$ARGON"
fi
if ! git -C "$ARGON" diff --quiet || ! git -C "$ARGON" diff --cached --quiet; then
    echo "Argon checkout has local changes; refusing to replace them" >&2
    exit 1
fi
if [ "$(git -C "$ARGON" rev-parse --verify HEAD 2>/dev/null || true)" != "$2" ]; then
    git -C "$ARGON" fetch --depth=1 "$1" "$2"
    git -C "$ARGON" checkout --detach "$2"
fi
if [ -e "$TREE/package/luci-theme-argon" ] && [ ! -L "$TREE/package/luci-theme-argon" ]; then
    echo "package/luci-theme-argon already exists and is not a managed symlink" >&2
    exit 1
fi
if [ ! -L "$TREE/package/luci-theme-argon" ] ||
    [ "$(readlink "$TREE/package/luci-theme-argon" 2>/dev/null || true)" != "$ARGON" ]; then
    ln -sfn "$ARGON" "$TREE/package/luci-theme-argon"
fi
# scripts/feeds install re-creates package/feeds/* symlinks on every run, which
# bumps directory mtimes and forces OpenWrt to rescan all packages and rebuild
# the kernel configuration. Skip update/install when nothing changed.
FEEDS_STAMP="$TREE/tmp/.ci-feeds.stamp"
FEEDS_STATE=$({ cat "$TREE/feeds.conf"; sed -n 's/^CONFIG_PACKAGE_\([^=]*\)=[ym]$/\1/p' "$TREE/.config"; } | sha256sum | cut -d' ' -f1)
feeds_head_matches() {
    feed=$1
    want=$(sed -n "s|^src-git $feed .*\\^\([0-9a-f]*\).*|\1|p" "$TREE/feeds.conf")
    [ -n "$want" ] || return 1
    [ "$(git -C "$TREE/feeds/$feed" rev-parse HEAD 2>/dev/null || true)" = "$want" ]
}
if [ -f "$FEEDS_STAMP" ] && [ "$(cat "$FEEDS_STAMP")" = "$FEEDS_STATE" ] &&
    [ -d "$TREE/package/feeds/packages" ] && [ -d "$TREE/package/feeds/luci" ]; then
    echo "Feeds already installed for current inputs; skipping update/install"
elif [ ! -f "$FEEDS_STAMP" ] &&
    [ -d "$TREE/package/feeds/packages" ] && [ -n "$(ls -A "$TREE/package/feeds/packages" 2>/dev/null)" ] &&
    [ -d "$TREE/package/feeds/luci" ] && [ -n "$(ls -A "$TREE/package/feeds/luci" 2>/dev/null)" ] &&
    [ -f "$TREE/tmp/.packageinfo" ] && feeds_head_matches packages && feeds_head_matches luci; then
    # Cached tree from an earlier CI revision without our stamp: verify feeds
    # are present at the locked revisions and adopt it without touching links.
    echo "Feeds already present in cached tree; recording stamp"
    mkdir -p "$TREE/tmp"
    printf '%s\n' "$FEEDS_STATE" > "$FEEDS_STAMP"
else
    ./scripts/feeds update packages luci
    printf '%s\n' "$PACKAGES" | xargs ./scripts/feeds install cgi-io luasrcdiet luci
    mkdir -p "$TREE/tmp"
    printf '%s\n' "$FEEDS_STATE" > "$FEEDS_STAMP"
fi
copy_if_changed "$P/port/host-patches/190-ttyd-foreign-uv-loop.patch" feeds/packages/utils/ttyd/patches/190-ttyd-foreign-uv-loop.patch
for change in 191-ttyd-package-defaults.patch 194-samba4-share-defaults.patch \
    195-openvswitch-crc32c.patch 196-batman-native-cfg80211.patch; do
    defaults="$P/port/host-patches/$change"
    git -C feeds/packages apply --reverse --check "$defaults" 2>/dev/null || git -C feeds/packages apply "$defaults"
done
sh "$P/port/scripts/apply-luci-patches.sh" "$TREE"
