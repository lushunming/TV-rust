#!/usr/bin/env bash
# 用 cargo-packager 生成 Linux 安装包（.deb / AppImage）。
#
# 与 package-linux.sh 的关系：
#   package-linux.sh -> 便携目录 dist/TVRust-linux-x64（tar.gz 分发）
#   packager.sh      -> 复用其中的 jar / runtime，交给 cargo-packager 出标准安装包
#
# 安装后布局（deb / AppImage 一致）：
#   /usr/bin/TVRust
#   /usr/lib/TVRust/spider-host-all.jar
#   /usr/lib/TVRust/runtime/bin/java
# Rust 侧的 bundle_resource_dirs() 会按「exe 上一级的 lib/TVRust」兜底查找，
# 所以安装版无需用户手工填 jar 路径，也不需要系统装 Java。
#
# 用法：
#   ./packaging/packager.sh
#   SKIP_PORTABLE=1 ./packaging/packager.sh     # 复用已构建的便携目录，只重打安装包
#   FORMATS=deb ./packaging/packager.sh         # 只出 deb
#   OUT=/tmp/TVRust-linux-x64 SKIP_PORTABLE=1 FORMATS=appimage ./packaging/packager.sh
#
# 依赖：cargo、JDK（JAVA_HOME 含 jlink）、cargo-packager
#   cargo install cargo-packager --locked
# AppImage 需要 appimagetool，cargo-packager 会自动下载到 ~/.cache/cargo-packager。

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PORTABLE="${OUT:-$ROOT/dist/TVRust-linux-x64}"
STAGE="$ROOT/tv-rust/bundle-assets"
FORMATS="${FORMATS:-deb,appimage}"
SKIP_PORTABLE="${SKIP_PORTABLE:-0}"

log() { printf '%s\n' "$*"; }
die() { printf 'ERROR: %s\n' "$*" >&2; exit 1; }

if [ "$SKIP_PORTABLE" != "1" ]; then
    JAR="${JAR:-$ROOT/spider-host/build/libs/spider-host-all.jar}"
    if [ ! -f "$JAR" ]; then
        log "building spider-host fatJar ..."
        ( cd "$ROOT/spider-host" && ./gradlew --quiet fatJar )
    fi
    OUT="$PORTABLE" JAR="$JAR" "$ROOT/packaging/package-linux.sh"
fi

[ -f "$PORTABLE/spider-host-all.jar" ] || die "缺少 jar: $PORTABLE/spider-host-all.jar"
[ -d "$PORTABLE/runtime" ] || die "缺少 jlink 运行时: $PORTABLE/runtime"

PACKAGER="${PACKAGER:-$(command -v cargo-packager || true)}"
if [ -z "$PACKAGER" ] && [ -x "$ROOT/.tools/cargo-packager/bin/cargo-packager" ]; then
    PACKAGER="$ROOT/.tools/cargo-packager/bin/cargo-packager"
fi
[ -n "$PACKAGER" ] || die "未找到 cargo-packager：cargo install cargo-packager --locked"

log "staging resources -> $STAGE"
rm -rf "$STAGE"
mkdir -p "$STAGE"
install -m 0644 "$PORTABLE/spider-host-all.jar" "$STAGE/spider-host-all.jar"
cp -a "$PORTABLE/runtime" "$STAGE/runtime"
for f in LICENSE.txt version.txt; do
    if [ -f "$PORTABLE/$f" ]; then
        install -m 0644 "$PORTABLE/$f" "$STAGE/$f"
    fi
done

log "cargo-packager: $PACKAGER"
log "formats       : $FORMATS"
cd "$ROOT/tv-rust"
"$PACKAGER" --release --formats "$FORMATS"

log ""
log "done, artifacts in $ROOT/dist/packager:"
ls -lh "$ROOT/dist/packager" 2>/dev/null || true
