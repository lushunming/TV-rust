# 打包说明（Windows / macOS / Linux）

三个平台各出一个便携包，内部结构一致：**主程序 + `spider-host-all.jar` + jlink 运行时**。
Rust 侧按"exe 同级目录"自动查找 jar 与 `runtime/bin/java`，所以三种包都不需要用户安装 Java。

**内置播放器依赖 libmpv，但默认不随包分发**：Windows 的 `mpv-2.dll` 有 118 MB，而多数用户用不到全部解码器。
应用内「设置 → 播放器 → 下载内置播放器组件」会从上游官方构建拉取（约 33 MB）并解包到用户缓存目录；
需要离线/内网分发时，再用 `-BundleLibMpv`（Windows）或 `BUNDLE_LIBMPV=1`（Linux）显式捆绑。

应用内下载会走 GitHub 加速镜像：按 `gitproxy → gh-proxy → ghfast → ghproxy.net` 依次探活，
用第一个通的下载；某个镜像下载失败会自动往后回退，全部失败才回退直连 `github.com`。
实测（同一网络）直连 33 MB 需 ~407 秒，经镜像 32 秒。

| 平台 | 脚本 | 产物 |
|---|---|---|
| Windows x64 | `package-windows.ps1` | `dist/TVRust-<ver>-win-x64.zip` |
| macOS (arm64/x64) | `package-macos.sh` | `dist/TVRust-<ver>-macos-<arch>.dmg`（内含 `TVRust.app`） |
| Linux x64 | `package-linux.sh` | `dist/TVRust-<ver>-linux-<arch>.tar.gz` |

## 重要前提：jlink 不能交叉

`jlink` 只能生成**运行它的那个平台**的运行时。因此：

- Windows 包必须在 Windows 上打；
- macOS 包必须在 macOS 上打（签名/公证同理）；
- Linux 包必须在 Linux 上打（或 Linux 容器）。

跨平台只能靠 CI 矩阵（见 `.github/workflows/package.yml`）或各自机器，不能用一台机器全部产出。

## 公共模块清单

`packaging/common/jlink-modules.txt` 是三平台唯一来源，改这里三边同时生效。**不要删减**：

- `jdk.crypto.ec`：ECDHE 握手，缺了所有 HTTPS 请求静默失败（表现为爬虫 init 报 `Not a JSON Object: null`、首页空白）；
- `jdk.charsets`：GBK/GB2312 解码，缺了中文站点解析失败。

## 安装包（cargo-packager）

便携包之外，Windows 还可以出标准安装包（开始菜单项、卸载项、图标、按用户安装免管理员）。
用的是 [cargo-packager](https://github.com/crabnebula-dev/cargo-packager)，配置写在
`tv-rust/Cargo.toml` 的 `[package.metadata.packager]`。

```powershell
# 一条命令：构建 jar/runtime -> 暂存资源 -> 生成 NSIS 安装包
powershell -ExecutionPolicy Bypass -File packaging\packager.ps1

# 复用已建好的 dist\TVRust-win-x64，只重打安装包
powershell -ExecutionPolicy Bypass -File packaging\packager.ps1 -SkipPortable
```

产物：`dist\packager\TVRust_<version>_x64-setup.exe`（实测 0.2.0 约 65 MB）。
安装后目录就是便携包的结构：`TVRust.exe` + `spider-host-all.jar` + `runtime\` 平铺在同一层，
所以 Rust 侧的「exe 同级目录」查找逻辑不用改。

脚本做的事：

1. 调用 `package-windows.ps1 -SkipZip` 构建 `TVRust.exe`、`spider-host-all.jar`、jlink runtime；
2. 把 jar / `runtime\` / `LICENSE.txt` / `version.txt` 复制到 `tv-rust\bundle-assets\`（已 gitignore）；
3. 在 `tv-rust` 里执行 `cargo-packager --release --formats nsis`，`resources` 按
   `{ src, target }` 映射到安装目录根，`runtime` 落到 `runtime\`；
4. 输出到 `dist\packager\`。

依赖：`cargo install cargo-packager --locked`，或把 `cargo-packager.exe` 放到 `.tools\cargo-packager\bin\`
（脚本会优先用 PATH，其次用这个本地目录）。NSIS 由 cargo-packager 自动下载到
`%LOCALAPPDATA%\.cargo-packager\NSIS`。

注意：

- 安装包默认**不**带 `mpv-2.dll`，内置播放器仍由应用内按需下载；需要离线分发就用
  `package-windows.ps1 -BundleLibMpv` 出便携 zip。
- 如果 `cargo install` 报 `failed to parse crate metadata at ...\.crates.toml`，说明该文件被误写成了
  cargo 镜像配置；把内容改成 `[v1]` 即可（它本应只存已安装二进制清单）。

### Linux（deb / AppImage）

```bash
./packaging/packager.sh                    # 便携目录 + deb + AppImage
SKIP_PORTABLE=1 ./packaging/packager.sh    # 复用已有便携目录，只重打安装包
FORMATS=deb ./packaging/packager.sh        # 只出 deb
```

产物在 `dist/packager/`：`TVRust_<version>_amd64.deb`、`TVRust_<version>_amd64.AppImage`。

安装后的布局和 Windows 不一样，cargo-packager 按 FHS 放：

```
/usr/bin/TVRust
/usr/lib/TVRust/spider-host-all.jar
/usr/lib/TVRust/runtime/bin/java
/usr/share/applications/TVRust.desktop
```

为了不用用户手工填 jar 路径，`core::settings::bundle_resource_dirs()` 会在 exe 同级、
`../lib/TVRust`、`../share/TVRust` 以及 AppImage 的 `$APPDIR/usr/lib/TVRust` 里依次找
jar / runtime / libmpv。deb 与 AppImage 用的是同一套 deb 目录结构，所以两者都命中
`usr/lib/TVRust`。

依赖：`cargo-packager`（`cargo install cargo-packager --locked`），以及构建机的 JDK（含 jlink）。
AppImage 的 `appimagetool` 由 cargo-packager 自动下载到 `~/.cache/cargo-packager`。
脚本未带可执行位时用 `chmod +x packaging/packager.sh` 或 `bash packaging/packager.sh` 运行。

AppImage 是用 linuxdeploy 拼的，它会把 AppDir 里所有 ELF（包括 jlink 运行时）都当依赖扫描，
JDK 内部 `libzip.so → libjvm.so` 这种运行期靠已加载库满足的关系会被误判为缺失。所以：
`Cargo.toml` 的 `appimage.excludedLibs` 排掉了 JDK 自带库，`packager.sh` 在构建 AppImage 前
把 `runtime/lib`、`runtime/lib/server` 挂进 `LD_LIBRARY_PATH` 让解析能过。

AppImage 还会卡在 AppRun 权限上：cargo-packager 下载 AppRun 时写成 0764，`cp` 进 AppDir 后
appimagetool 会以“别人无法执行”为由拒绝出包。它在文件已存在时不会重复下载，所以
`packager.sh` 里的 `ensure_apprun` 先把 AppRun 放进 `~/.cache/.cargo-packager/AppImage/`
并 `chmod 0755`。CI 里还有一步 `Smoke test AppImage`：解包后直接跑 `runtime/bin/java -version`，
避免发出运行时坏掉的 AppImage。

### macOS

仍走 `package-macos.sh`：cargo-packager 的 .app 会把 resources 放进 `Contents/Resources/`，
而应用是在 `Contents/MacOS/`（exe 同级）找资源，两者对不上；要接过来需要把资源目标映射到
`Contents/MacOS` 或再改一次资源定位逻辑。

## Windows

```powershell
powershell -ExecutionPolicy Bypass -File packaging\package-windows.ps1 -Jdk "D:\devtools\corretto-25"
# 只换 jar / 只重打 zip：
powershell -ExecutionPolicy Bypass -File packaging\package-windows.ps1 -SkipCargoBuild -SkipHostJar
# 改了模块清单，需要重建运行时：
powershell -ExecutionPolicy Bypass -File packaging\package-windows.ps1 -SkipCargoBuild -SkipHostJar -RecreateRuntime
```

参数：`-Output`、`-Jdk`、`-Version`、`-GradleCmd`、`-SkipHostJar`、`-SkipCargoBuild`、`-RecreateRuntime`、`-BundleLibMpv`、`-LibMpv`、`-LibMpvArchive`、`-LibMpvUrl`、`-LibMpvTag`、`-SkipLibMpv`、`-SkipZip`。

### libmpv（Windows）

**默认不捆绑**（`mpv-2.dll` 约 118 MB，超过 GitHub 单文件 100 MB 上限，且属于第三方构建产物）。
包体积因此从 ~142 MB 降到 ~95 MB，用户首次使用内置播放器时在应用内一键下载（约 33 MB）。

默认行为：**跳过 libmpv**（不下载、不拷贝，包大小 ~95 MB）。
应用内点「下载内置播放器组件」即可，无需任何本地准备。

需要把 libmpv 打进包（离线部署/内网）时，才走下面的解析：

1. `-LibMpv <dll>` 显式指定
2. `tv-rust\libmpv\cache\libmpv-2.dll`（上次下载的缓存）
3. `tv-rust\libmpv\dev\libmpv-2.dll`、`tv-rust\libmpv\libmpv-2.dll`、`tv-rust\libmpv\mpv-2.dll`、`dist\mpv\mpv-2.dll`（本地已有）
4. 本地压缩包 `tv-rust\libmpv\mpv-dev.7z` 或 `tv-rust\libmpv\cache\mpv-dev.7z`
5. `-LibMpvArchive <7z>` 指定的压缩包
6. `-LibMpvUrl <url>` 指定的下载地址
7. 查 GitHub API 取 `zhongfly/mpv-winbuild` 最新 release 的 `mpv-dev-x86_64-*.7z`（可用 `-LibMpvTag <tag>` 锁定版本）

下载的压缩包存为 `tv-rust\libmpv\cache\mpv-dev.7z`，再从里面抽出 `libmpv-2.dll`；最终**改名复制为 `mpv-2.dll` 放到包根目录**（Rust 侧按 exe 同级查找）。

```powershell
# 默认：不捆绑 libmpv（应用内按需下载）
powershell -ExecutionPolicy Bypass -File packaging\package-windows.ps1

# 捆绑 libmpv（离线/内网部署）
powershell -ExecutionPolicy Bypass -File packaging\package-windows.ps1 -BundleLibMpv

# 离线：用已经下好的压缩包（隐含 -BundleLibMpv）
powershell -ExecutionPolicy Bypass -File packaging\package-windows.ps1 -LibMpvArchive D:\mpv-dev-x86_64-20261124-git-35efcf53d5.7z

# 锁定 mpv 版本，避免每次构建拿到不同版本
powershell -ExecutionPolicy Bypass -File packaging\package-windows.ps1 -BundleLibMpv -LibMpvTag 2026-11-24-35efcf53d5

# 用已解压的 dll
powershell -ExecutionPolicy Bypass -File packaging\package-windows.ps1 -LibMpv D:\mpv\libmpv-2.dll

# 只验证组装、不生成 zip
powershell -ExecutionPolicy Bypass -File packaging\package-windows.ps1 -SkipHostJar -SkipCargoBuild -SkipZip
```

依赖与失败行为：

- 解包 7z 需要 **7-Zip**（Windows 自带 `tar.exe` 不支持 LZMA，会报 `LZMA codec is unsupported`）；脚本会依次查 `%ProgramW6432%` / `%ProgramFiles%` / `%ProgramFiles(x86)%` / 注册表 `HKLM\SOFTWARE\7-Zip`，都没有则报错并提示改用 `-LibMpv`。
- 最终仍拿不到 dll 时脚本**直接报错退出**，不会打出一个"内置播放器不可用"的包。
- 下载走 `https://api.github.com` + `https://github.com`，被墙/内网时用 `-LibMpvArchive` 离线路径。

## macOS

```bash
JAVA_HOME=$(/usr/libexec/java_home -v 25) ./packaging/package-macos.sh
# 正式分发（Developer ID + 后续公证）：
SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" ./packaging/package-macos.sh
```

- 结构：`TVRust.app/Contents/MacOS/{TVRust, spider-host-all.jar, runtime/}`；
  jar 与 runtime 放在 `MacOS/` 是为了让 Rust 侧"exe 同级目录"直接命中，无需改代码；
- libmpv：`LIBMPV_DYLIB=/opt/homebrew/lib/libmpv.dylib ./packaging/package-macos.sh` 可把 `libmpv.dylib` 放进 `Contents/MacOS/`；
  不指定时用系统/Homebrew 的 libmpv；
- 图标：放 `packaging/common/icon.icns` 会自动写入 `Contents/Resources` 与 `Info.plist`；
- 默认 ad-hoc 签名（`-`），只能本机运行；对外分发必须 Developer ID 签名 + `notarytool` 公证，否则 Gatekeeper 拦截。

## Linux

```bash
JAVA_HOME=/usr/lib/jvm/temurin-25-jdk ./packaging/package-linux.sh
# 显式捆绑 libmpv（连同依赖库一起打进包）
BUNDLE_LIBMPV=1 LIBMPV_ARCHIVE=/root/pkgs/libmpv2_0.42.0-1ubuntu1_amd64.deb ./packaging/package-linux.sh
```

**默认不捆绑 libmpv**：Linux 用户基本都装了 `mpv`（Debian/Ubuntu/Fedora/Arch 都有），
包内不带 `libmpv.so.2`，体积小 118 MB。应用启动时自动找系统的 `libmpv.so.2`。

需要捆绑时（`BUNDLE_LIBMPV=1` 或指定 `LIBMPV_SO` / `LIBMPV_ARCHIVE` / `LIBMPV_URL` 任一），获取顺序：

1. `LIBMPV_SO=<libmpv.so.2>` 显式指定已解压的库
2. `tv-rust/libmpv/cache/libmpv.so.2`（上次抽取的缓存）
3. `tv-rust/libmpv/lib/libmpv.so.2`、`tv-rust/libmpv/libmpv.so.2`
4. `LIBMPV_ARCHIVE=<deb/rpm>` 或缓存目录/`tv-rust/libmpv/` 下的 `.deb`/`.rpm`
5. `LIBMPV_URL=<url>`（.deb / .rpm / .tar.xz / 裸 .so）
6. 发行版仓库：`apt-get download libmpv2`（次选 `libmpv1`）→ `dnf download mpv-libs` → `pacman -Sw mpv`

**为什么 Linux 不能只拷一个 `libmpv.so.2`**：它是动态链接的（依赖 ffmpeg/libass/libplacebo 等）。脚本在拷完后会跑 `ldd`，
把非基础库（排除 glibc/libstdc++/libm 等）一并复制到包内 `libmpv/` 目录，然后：

- 有 `patchelf` → 给 `libmpv.so.2` 设 `rpath=$ORIGIN/libmpv`，直接 `./tv-rust` 即可；
- 无 `patchelf` → 包内附 `tv-rust.sh` 包装脚本，用 `LD_LIBRARY_PATH` 指向 `libmpv/`，运行 `./tv-rust.sh`。

其他要点：

- 建议在较老的发行版（如 Ubuntu 22.04）构建，避免 glibc 版本过高导致老系统跑不起来；
- 解包依赖：`.deb` 优先用 `dpkg-deb`（Debian/Ubuntu 构建机自带，可处理 `data.tar.zst`）；无则用 `ar`+`tar`，此时 `.zst` 需装 `zstd`；`.rpm` 需 `rpm2cpio`+`cpio`；
- 运行期依赖：GL（`libGL.so.1`）、`libxkbcommon`，以及 X11/Wayland 之一的桌面会话；
- `runtime/bin/java` 与 `tv-rust` 保持 0755 可执行位（脚本已处理）；
- 获取失败会直接 `die`（不会静默出发一个内置播放器不可用的包），`SKIP_LIBMPV=1` 仍可强制跳过。

## CI

`.github/workflows/package.yml` 提供 Windows / Linux 矩阵：各自 `cargo build --release` + `jlink` + 便携包，
再用 cargo-packager 出安装包（Windows: `TVRust_<version>_x64-setup.exe`；Linux: `.deb` + `.AppImage`），
全部以 artifact 上传。推 `v*` tag 时会把 tag 版本写回 `tv-rust/Cargo.toml`，保证安装包文件名与
Release 版本一致，然后自动发布 Release。

触发方式：手动 `workflow_dispatch`（只出 artifact，不发布），或推送 `v*` tag。

cargo-packager 在 CI 里用 `cargo install cargo-packager --locked --version 0.11.8` 安装，
并用 `actions/cache` 缓存 `~/.cargo/bin/cargo-packager*`；NSIS / linuxdeploy 由 cargo-packager
在构建时自动下载（linuxdeploy 以 `--appimage-extract-and-run` 运行，runner 不需要 FUSE）。

## 自更新发布

应用内「设置 → 软件更新」支持检查更新、下载进度（不做哈希/签名校验）：

- **Windows**：下载 NSIS `.exe` 安装包，校验后退出应用并运行安装程序；
- **Ubuntu**：下载 `.deb` 安装包，校验后调用系统安装器打开（安装完成后手动重启）；
- **其他平台**：打开 GitHub Release 发布页手动下载。

默认更新清单地址：
`https://github.com/lushunming/TV-rust/releases/latest/download/latest.json`，也可在设置页修改。
清单格式（按平台区分安装包）：

```json
{
  "version": "1.0.2",
  "notes": "更新说明",
  "page_url": "https://github.com/lushunming/TV-rust/releases/tag/v1.0.2",
  "assets": {
    "windows-x64": { "url": ".../TVRust_1.0.2_x64-setup.exe", "size": 123 },
    "linux-x64": { "url": ".../TVRust_1.0.2_amd64.deb", "size": 123 }
  }
}
```

发布新版本时：

1. 打出安装包：Windows 用 `packaging\packager.ps1` 出 `TVRust_<ver>_x64-setup.exe`，Ubuntu 用 `packaging/packager.sh`（`FORMATS=deb`）出 `TVRust_<ver>_amd64.deb`；
2. 用私钥生成 `latest.json`：

```powershell
powershell -ExecutionPolicy Bypass -File packaging\make-update-manifest.ps1 `
  -WindowsExe dist\packager\TVRust_1.0.2_x64-setup.exe `
  -UbuntuDeb dist\packager\TVRust_1.0.2_amd64.deb `
  -BaseUrl https://github.com/lushunming/TV-rust/releases/download/v1.0.2 `
  -PageUrl https://github.com/lushunming/TV-rust/releases/tag/v1.0.2 `
  -Notes "本次更新说明" `
  -Out dist\latest.json
```

3. 把 `.exe`、`.deb` 与 `latest.json` 一起上传到对应的 GitHub Release。

更新安装包缓存位于 `%AppData%\TV-Multiplatform\cache\updates\v<版本>\`。

### CI 自动发布（GitHub Actions）

`.github/workflows/package.yml` 在推送 `v*` tag（或手动填写 tag）时会自动：

1. 构建 Windows NSIS `setup.exe` 与 Ubuntu `.deb` + `.AppImage`（不再发布便携压缩包）；
2. 在 release job 中为 exe / deb 生成 `assets` 映射（只包含下载地址与文件大小）；
3. 将 `setup.exe` / `.deb` / `.AppImage` / `latest.json` 一起上传到 GitHub Release。

无需额外配置 Secrets。

## 数据目录

| 平台 | 位置 |
|---|---|
| Windows | `%AppData%\TV-Multiplatform\cache` |
| macOS | `~/Library/Caches/TV-Multiplatform` |
| Linux | `~/.cache/TV-Multiplatform` |

日志：`cache/rust/tv-rust.log`、`cache/rust/spider-host.log`、`cache/log/spider-host.log`。
