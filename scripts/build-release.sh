#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.0.1}"
ARCH="amd64"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIST="$ROOT/dist"
PKG_NAME="agentcompgui_${VERSION}_${ARCH}"
DEB_DIR="$DIST/$PKG_NAME"
TAR_DIR="$DIST/agentcompgui-${VERSION}-linux-x86_64"

echo "Building release binary..."
cd "$ROOT"
cargo build --release

rm -rf "$DEB_DIR" "$TAR_DIR"
mkdir -p "$DEB_DIR/DEBIAN" \
         "$DEB_DIR/usr/bin" \
         "$DEB_DIR/usr/share/applications" \
         "$DEB_DIR/usr/share/icons/hicolor/scalable/apps"

cp "$ROOT/target/release/agentcompgui" "$DEB_DIR/usr/bin/agentcompgui"
chmod 755 "$DEB_DIR/usr/bin/agentcompgui"
cp "$ROOT/assets/agentcompgui-icon.svg" "$DEB_DIR/usr/share/icons/hicolor/scalable/apps/agentcompgui.svg"

cat > "$DEB_DIR/usr/share/applications/agentcompgui.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=AgentCompGUI
Comment=Dual-Agent Starter & Onboarding Kit (Antigravity + Claude Code)
Exec=/usr/bin/agentcompgui
Icon=agentcompgui
StartupWMClass=agentcompgui
Terminal=false
Categories=Development;Utility;
EOF

cat > "$DEB_DIR/DEBIAN/control" <<EOF
Package: agentcompgui
Version: ${VERSION}
Section: devel
Priority: optional
Architecture: ${ARCH}
Maintainer: AgentCompGUI <dev@local>
Description: Dual-Agent Starter & Onboarding Kit for Antigravity and Claude Code
 Desktop starter kit for developers adopting both agents: guided exercises,
 cross-agent tips, and side-by-side token, cache and context views.
EOF

chmod 755 "$DEB_DIR/DEBIAN"
chmod 644 "$DEB_DIR/DEBIAN/control"
chmod -R go-w "$DEB_DIR"

dpkg-deb --build "$DEB_DIR" "$DIST/${PKG_NAME}.deb"
rm -rf "$DEB_DIR"

# Also create a portable tarball with install.sh
mkdir -p "$TAR_DIR"
cp "$ROOT/target/release/agentcompgui" "$TAR_DIR/agentcompgui"
cp "$ROOT/assets/agentcompgui-icon.svg" "$TAR_DIR/agentcompgui.svg"
cat > "$TAR_DIR/install.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
PREFIX="${HOME}/.local"
mkdir -p "$PREFIX/bin" "$PREFIX/share/applications" "$PREFIX/share/icons/hicolor/scalable/apps"
install -m 755 "$DIR/agentcompgui" "$PREFIX/bin/agentcompgui"
install -m 644 "$DIR/agentcompgui.svg" "$PREFIX/share/icons/hicolor/scalable/apps/agentcompgui.svg"
cat > "$PREFIX/share/applications/agentcompgui.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=AgentCompGUI
Comment=Dual-Agent Starter & Onboarding Kit (Antigravity + Claude Code)
Exec=$PREFIX/bin/agentcompgui
Icon=agentcompgui
StartupWMClass=agentcompgui
Terminal=false
Categories=Development;Utility;
DESK
echo "Installed AgentCompGUI to $PREFIX/bin/agentcompgui"
EOF
chmod +x "$TAR_DIR/install.sh"

tar -czf "$DIST/agentcompgui-${VERSION}-linux-x86_64.tar.gz" -C "$DIST" "agentcompgui-${VERSION}-linux-x86_64"
rm -rf "$TAR_DIR"

ls -lh "$DIST/${PKG_NAME}.deb" "$DIST/agentcompgui-${VERSION}-linux-x86_64.tar.gz"
