//! 应用自更新（安装包模式）：
//! - Windows：下载 `.exe` 安装包，下载完成后退出应用并运行安装程序
//! - Ubuntu/Linux：下载 `.deb` 安装包，下载完成后调用系统安装器打开
//! - 其他平台 / 无对应资产：打开 Releases 发布页手动下载
//!
//! 清单 `latest.json` 格式：
//! ```json
//! {
//!   "version": "1.0.2",
//!   "notes": "更新说明",
//!   "page_url": "https://github.com/owner/repo/releases/tag/v1.0.2",
//!   "assets": {
//!     "windows-x64": { "url": "...", "size": 123 },
//!     "linux-x64":   { "url": "...", "size": 123 }
//!   }
//! }
//! ```

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 默认更新清单地址（GitHub Release 的 latest.json 资产）
pub const DEFAULT_UPDATE_FEED: &str =
    "https://github.com/lushunming/TV-rust/releases/latest/download/latest.json";

/// 未提供 page_url 时的兜底发布页
pub const DEFAULT_RELEASE_PAGE: &str =
    "https://github.com/lushunming/TV-rust/releases/latest";

/// GitHub 加速镜像（与 libmpv 下载保持一致：前缀式代理，把原始 GitHub URL 拼在后面）。
/// 依次探测，用第一个通的；全部不通或下载失败则回退直连。
struct Mirror {
    name: &'static str,
    base: &'static str,
    ping: &'static str,
}

const MIRRORS: &[Mirror] = &[
    Mirror {
        name: "gitproxy",
        base: "https://api.gitproxy.dev/",
        ping: "https://api.gitproxy.dev/https://raw.githubusercontent.com/octocat/Hello-World/master/README",
    },
    Mirror {
        name: "gh-proxy",
        base: "https://gh-proxy.com/",
        ping: "https://gh-proxy.com/https://raw.githubusercontent.com/octocat/Hello-World/master/README",
    },
    Mirror {
        name: "ghfast",
        base: "https://ghfast.top/",
        ping: "https://ghfast.top/https://raw.githubusercontent.com/octocat/Hello-World/master/README",
    },
    Mirror {
        name: "ghproxy.net",
        base: "https://ghproxy.net/",
        ping: "https://ghproxy.net/https://raw.githubusercontent.com/octocat/Hello-World/master/README",
    },
];

const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

fn is_github_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("https://github.com/")
        || lower.starts_with("http://github.com/")
        || lower.starts_with("https://raw.githubusercontent.com/")
        || lower.starts_with("https://gist.githubusercontent.com/")
}

/// 生成候选下载源（仅 GitHub 地址使用镜像；其他地址直连）
fn mirror_url_candidates(direct_url: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if is_github_url(direct_url) {
        for m in MIRRORS {
            out.push((m.name.to_string(), format!("{}{}", m.base, direct_url)));
        }
    }
    out.push(("direct".to_string(), direct_url.to_string()));
    out
}

/// 下载前探活镜像（拉十几字节小文件，5 秒超时）
fn live_candidates(
    client: &reqwest::blocking::Client,
    direct_url: &str,
    cancel: &AtomicBool,
    tag: &str,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut direct = None;
    for (name, url) in mirror_url_candidates(direct_url) {
        if name == "direct" {
            direct = Some((name, url));
            continue;
        }
        if cancel.load(Ordering::SeqCst) {
            continue;
        }
        let Some(m) = MIRRORS.iter().find(|m| m.name == name) else {
            continue;
        };
        if mirror_alive(client, m.ping) {
            crate::core::log::info(format!("{tag}: 镜像 {} 可用", m.name));
            out.push((name, url));
        } else {
            crate::core::log::info(format!("{tag}: 镜像 {} 不可用，跳过", m.name));
        }
    }
    out.push(direct.unwrap_or_else(|| ("direct".to_string(), direct_url.to_string())));
    out
}

fn mirror_alive(client: &reqwest::blocking::Client, ping_url: &str) -> bool {
    client
        .get(ping_url)
        .timeout(PROBE_TIMEOUT)
        .send()
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAsset {
    pub url: String,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    /// 当前平台没有安装包时打开的发布页
    #[serde(default)]
    pub page_url: String,
    /// 平台资产：windows-x64 / linux-x64 等
    #[serde(default)]
    pub assets: HashMap<String, UpdateAsset>,
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    /// 规范化版本号（不带 v）
    pub version: String,
    pub notes: String,
    pub page_url: String,
    /// 当前平台的安装包资产；None 表示当前平台没有自动安装包，应打开页面
    pub asset: Option<UpdateAsset>,
}

impl UpdateInfo {
    pub fn display_version(&self) -> String {
        format!("v{}", self.version)
    }
}

/// 支持的安装包类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallerKind {
    Exe,
    Deb,
}

impl InstallerKind {
    pub fn label(self) -> &'static str {
        match self {
            InstallerKind::Exe => "EXE 安装包",
            InstallerKind::Deb => "DEB 安装包",
        }
    }
}

#[derive(Debug, Clone)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate {
        current: String,
        latest: String,
    },
    Available(UpdateInfo),
    Downloading {
        version: String,
        got: u64,
        total: u64,
    },
    Verifying {
        version: String,
    },
    Ready {
        version: String,
        installer: PathBuf,
        kind: InstallerKind,
    },
    Failed(String),
    Cancelled,
}

impl Default for UpdateState {
    fn default() -> Self {
        UpdateState::Idle
    }
}

impl UpdateState {
    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            UpdateState::Checking
                | UpdateState::Downloading { .. }
                | UpdateState::Verifying { .. }
        )
    }
}

#[derive(Default)]
pub struct UpdateManager {
    state: UpdateState,
    rx: Option<Receiver<UpdateState>>,
    cancel: Arc<AtomicBool>,
}

impl UpdateManager {
    pub fn new() -> Self {
        Self {
            state: UpdateState::Idle,
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn state(&self) -> UpdateState {
        self.state.clone()
    }

    /// 顶栏通知文案
    pub fn notice(&self) -> Option<String> {
        match &self.state {
            UpdateState::Available(info) => Some(format!("发现新版本 {}", info.display_version())),
            UpdateState::Ready { version, .. } => Some(format!("更新已就绪 v{version}")),
            _ => None,
        }
    }

    pub fn ready_info(&self) -> Option<(String, PathBuf, InstallerKind)> {
        match &self.state {
            UpdateState::Ready {
                version,
                installer,
                kind,
            } => Some((version.clone(), installer.clone(), *kind)),
            _ => None,
        }
    }

    /// 后台检查更新；`silent` 为 true 时失败只写日志（用于启动自动检查）
    pub fn check(&mut self, feed_url: String, ctx: &egui::Context, silent: bool) {
        if self.state.is_busy() {
            return;
        }
        let url = feed_url.trim().to_string();
        let current = env!("CARGO_PKG_VERSION").to_string();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.state = UpdateState::Checking;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = fetch_manifest(&url).and_then(|m| {
                let latest = normalize_version(&m.version);
                let cur = parse_version(&current)?;
                let new_ver = parse_version(&latest)?;
                if new_ver > cur {
                    Ok((latest.clone(), Some(info_from_manifest(m)?)))
                } else {
                    Ok((latest, None))
                }
            });
            let ev = match result {
                Ok((_latest, Some(info))) => {
                    if let Some(asset) = &info.asset {
                        crate::core::log::info(format!(
                            "检查更新：发现新版本 {}（当前平台 {} 有可用安装包）",
                            info.display_version(),
                            platform_key()
                        ));
                        let _ = asset;
                    } else {
                        crate::core::log::info(format!(
                            "检查更新：发现新版本 {}（当前平台 {} 无自动安装包，将打开发布页）",
                            info.display_version(),
                            platform_key()
                        ));
                    }
                    UpdateState::Available(info)
                }
                Ok((latest, None)) => {
                    crate::core::log::info(format!(
                        "检查更新：已是最新版本（当前 v{current}，最新 v{latest}）"
                    ));
                    UpdateState::UpToDate {
                        current: current.clone(),
                        latest,
                    }
                }
                Err(e) => {
                    crate::core::log::warn(format!("检查更新失败: {e:#}"));
                    if silent {
                        UpdateState::Idle
                    } else {
                        UpdateState::Failed(format!("检查更新失败: {e:#}"))
                    }
                }
            };
            let _ = tx.send(ev);
            ctx.request_repaint();
        });
    }

    /// 后台下载安装包
    pub fn download(&mut self, info: UpdateInfo, ctx: &egui::Context) {
        if self.state.is_busy() {
            return;
        }
        let Some(asset) = info.asset.clone() else {
            return;
        };
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.state = UpdateState::Checking;
        let ctx = ctx.clone();
        let version = info.version.clone();
        std::thread::spawn(move || {
            let ctx_progress = ctx.clone();
            let tx_progress = tx.clone();
            let progress = move |s: UpdateState| {
                let _ = tx_progress.send(s);
                ctx_progress.request_repaint();
            };
            let res = download_installer(&version, &asset, &cancel, &progress);
            let final_state = match res {
                Ok((installer, kind)) => {
                    crate::core::log::info(format!(
                        "更新安装包已就绪: v{} {} -> {}",
                        version,
                        kind.label(),
                        installer.display()
                    ));
                    UpdateState::Ready {
                        version: version.clone(),
                        installer,
                        kind,
                    }
                }
                Err(e) => {
                    let msg = format!("{e:#}");
                    if msg.contains("cancelled") {
                        UpdateState::Cancelled
                    } else {
                        crate::core::log::error(format!("更新下载失败: {msg}"));
                        UpdateState::Failed(format!("更新失败: {msg}"))
                    }
                }
            };
            let _ = tx.send(final_state);
            ctx.request_repaint();
        });
    }

    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// 每帧调用：抽干后台线程发来的状态
    pub fn poll(&mut self) {
        let mut latest: Option<UpdateState> = None;
        if let Some(rx) = &self.rx {
            while let Ok(s) = rx.try_recv() {
                let finished = !s.is_busy();
                latest = Some(s);
                if finished {
                    break;
                }
            }
        }
        if let Some(s) = latest {
            self.state = s;
        }
        if !self.state.is_busy() {
            self.rx = None;
        }
    }
}

/// 当前平台标识（与 latest.json 的 assets key 对应）
pub fn platform_key() -> String {
    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "unknown"
    };
    let arch = if cfg!(target_arch = "x86_64") {
        "x64"
    } else if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "unknown"
    };
    format!("{os}-{arch}")
}

fn normalize_version(v: &str) -> String {
    v.trim().trim_start_matches(['v', 'V']).to_string()
}

fn parse_version(v: &str) -> Result<semver::Version> {
    let norm = normalize_version(v);
    semver::Version::parse(&norm).with_context(|| format!("版本号格式错误: {v}"))
}

fn validate_asset(asset: &UpdateAsset, key: &str) -> Result<()> {
    let url = asset.url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        bail!("更新清单资产 {key} 的下载地址无效: {url}");
    }
    Ok(())
}

fn info_from_manifest(m: UpdateManifest) -> Result<UpdateInfo> {
    let version = normalize_version(&m.version);
    if version.is_empty() {
        bail!("更新清单缺少 version");
    }
    for (k, a) in &m.assets {
        validate_asset(a, k)?;
    }
    let key = platform_key();
    let asset = m.assets.get(&key).cloned().map(|mut a| {
        a.url = a.url.trim().to_string();
        a
    });
    let page_url = m.page_url.trim().to_string();
    let page_url = if page_url.is_empty() {
        DEFAULT_RELEASE_PAGE.to_string()
    } else {
        page_url
    };
    Ok(UpdateInfo {
        version,
        notes: m.notes,
        page_url,
        asset,
    })
}

fn fetch_manifest(feed_url: &str) -> Result<UpdateManifest> {
    if feed_url.is_empty() {
        bail!("未配置更新源地址");
    }
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .user_agent(format!("TVRust/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .context("创建 HTTP 客户端失败")?;
    let cancel = AtomicBool::new(false);
    let candidates = live_candidates(&client, feed_url, &cancel, "更新清单");
    let mut last_err: Option<anyhow::Error> = None;
    for (name, url) in candidates {
        crate::core::log::info(format!("更新清单: 尝试下载源 {name}"));
        match fetch_manifest_from(&client, &url) {
            Ok(m) => {
                crate::core::log::info(format!("更新清单: 读取成功（源 {name}）"));
                return Ok(m);
            }
            Err(e) => {
                crate::core::log::warn(format!("更新清单: 源 {name} 失败: {e}，尝试下一个"));
                last_err = Some(e);
            }
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow!("无法获取更新清单")))
}

fn fetch_manifest_from(client: &reqwest::blocking::Client, url: &str) -> Result<UpdateManifest> {
    let resp = client
        .get(url)
        .timeout(Duration::from_secs(20))
        .send()
        .with_context(|| format!("请求更新清单失败: {url}"))?;
    if !resp.status().is_success() {
        bail!("更新清单返回 HTTP {}", resp.status());
    }
    let text = resp.text().context("读取更新清单失败")?;
    let text = text.trim_start_matches('\u{feff}');
    let manifest: UpdateManifest =
        serde_json::from_str(text).context("解析更新清单 JSON 失败")?;
    let _ = info_from_manifest(manifest.clone())?;
    Ok(manifest)
}

fn downloads_root() -> PathBuf {
    crate::core::paths::cache_root().join("updates")
}

/// 从 URL 提取文件名并判断安装包类型
fn installer_kind_from_filename(name: &str) -> Result<InstallerKind> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".exe") {
        Ok(InstallerKind::Exe)
    } else if lower.ends_with(".deb") {
        Ok(InstallerKind::Deb)
    } else {
        bail!("更新资产不是 .exe / .deb 安装包: {name}");
    }
}

fn safe_file_name(url: &str) -> String {
    let base = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .rsplit('/')
        .next()
        .unwrap_or("");
    let cleaned: String = base
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    if cleaned.is_empty() {
        "TVRust-installer.exe".to_string()
    } else {
        cleaned
    }
}

fn download_installer<F: Fn(UpdateState)>(
    version: &str,
    asset: &UpdateAsset,
    cancel: &AtomicBool,
    progress: &F,
) -> Result<(PathBuf, InstallerKind)> {
    download_installer_to(version, asset, cancel, progress, &downloads_root())
}

fn download_installer_to<F: Fn(UpdateState)>(
    version: &str,
    asset: &UpdateAsset,
    cancel: &AtomicBool,
    progress: &F,
    root: &Path,
) -> Result<(PathBuf, InstallerKind)> {
    let filename = safe_file_name(&asset.url);
    let kind = installer_kind_from_filename(&filename)?;

    // 平台与安装包类型匹配校验
    if cfg!(target_os = "windows") && kind != InstallerKind::Exe {
        bail!("Windows 平台的更新资产必须是 .exe 安装包，收到: {filename}");
    }
    if cfg!(target_os = "linux") && kind != InstallerKind::Deb {
        bail!("Ubuntu/Linux 平台的更新资产必须是 .deb 安装包，收到: {filename}");
    }

    let work_dir = root.join(format!("v{version}"));
    if work_dir.exists() {
        fs::remove_dir_all(&work_dir)
            .with_context(|| format!("清理旧更新目录失败: {}", work_dir.display()))?;
    }
    fs::create_dir_all(&work_dir)?;
    let final_path = work_dir.join(&filename);
    let part_path = work_dir.join(format!("{filename}.part"));

    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(1800))
        .user_agent(format!("TVRust/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .context("创建下载客户端失败")?;

    let candidates = live_candidates(&client, &asset.url, cancel, "更新安装包");
    let mut last_err: Option<anyhow::Error> = None;
    let mut downloaded: Option<(u64, u64)> = None;
    for (name, url) in candidates {
        if cancel.load(Ordering::SeqCst) {
            bail!("cancelled");
        }
        crate::core::log::info(format!("更新安装包: 尝试下载源 {name}"));
        progress(UpdateState::Downloading {
            version: version.to_string(),
            got: 0,
            total: asset.size.unwrap_or(0),
        });
        match download_installer_stream(
            &client,
            &url,
            &part_path,
            version,
            asset.size,
            cancel,
            progress,
        ) {
            Ok((got, total)) => {
                if let Some(expected) = asset.size {
                    if expected > 0 && got != expected {
                        let _ = fs::remove_file(&part_path);
                        let msg = format!(
                            "文件大小不匹配（期望 {expected} 字节，实际 {got} 字节）"
                        );
                        crate::core::log::warn(format!(
                            "更新安装包: 源 {name} 下载不完整/异常: {msg}，尝试下一个"
                        ));
                        last_err = Some(anyhow!(msg));
                        continue;
                    }
                }
                crate::core::log::info(format!(
                    "更新安装包: 下载完成（源 {name}，{got} 字节）"
                ));
                downloaded = Some((got, total.max(got)));
                break;
            }
            Err(e) => {
                if cancel.load(Ordering::SeqCst) {
                    let _ = fs::remove_file(&part_path);
                    bail!("cancelled");
                }
                crate::core::log::warn(format!(
                    "更新安装包: 源 {name} 失败: {e}，尝试下一个"
                ));
                let _ = fs::remove_file(&part_path);
                last_err = Some(e);
            }
        }
    }
    let Some((got, total)) = downloaded else {
        return Err(last_err.unwrap_or_else(|| anyhow!("没有可用的下载源")));
    };

    progress(UpdateState::Downloading {
        version: version.to_string(),
        got,
        total,
    });
    progress(UpdateState::Verifying {
        version: version.to_string(),
    });

    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    fs::rename(&part_path, &final_path).context("保存更新安装包失败")?;
    Ok((final_path, kind))
}

/// 从单一来源流式下载安装包（失败由上层切换到下一个镜像重试）
fn download_installer_stream<F: Fn(UpdateState)>(
    client: &reqwest::blocking::Client,
    url: &str,
    part_path: &Path,
    version: &str,
    size_hint: Option<u64>,
    cancel: &AtomicBool,
    progress: &F,
) -> Result<(u64, u64)> {
    let mut resp = client
        .get(url)
        .timeout(Duration::from_secs(1800))
        .send()
        .with_context(|| format!("下载请求失败: {url}"))?;
    if !resp.status().is_success() {
        bail!("下载失败: HTTP {}", resp.status());
    }
    if let Some(ct) = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    {
        if ct.to_ascii_lowercase().contains("text/html") {
            bail!("下载源返回网页而不是安装包（Content-Type: {ct}）");
        }
    }
    let total = size_hint
        .filter(|v| *v > 0)
        .or_else(|| resp.content_length())
        .unwrap_or(0);
    let mut file = File::create(part_path).context("创建更新安装包文件失败")?;
    let mut buf = [0u8; 64 * 1024];
    let mut got: u64 = 0;
    let mut last_report = Instant::now() - Duration::from_secs(1);
    loop {
        if cancel.load(Ordering::SeqCst) {
            drop(file);
            let _ = fs::remove_file(part_path);
            bail!("cancelled");
        }
        let n = resp.read(&mut buf).context("读取更新安装包数据失败")?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).context("写入更新安装包失败")?;
        got += n as u64;
        if last_report.elapsed() >= Duration::from_millis(120) {
            progress(UpdateState::Downloading {
                version: version.to_string(),
                got,
                total,
            });
            last_report = Instant::now();
        }
    }
    file.flush().ok();
    drop(file);
    if cancel.load(Ordering::SeqCst) {
        let _ = fs::remove_file(part_path);
        bail!("cancelled");
    }
    if got == 0 {
        let _ = fs::remove_file(part_path);
        bail!("下载到的安装包为空");
    }
    Ok((got, total))
}

/// 打开外部发布页 / 下载页
pub fn open_url(url: &str) -> Result<()> {
    let url = url.trim();
    if url.is_empty() {
        bail!("发布页地址为空");
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/C", "start", "", url]);
        cmd.creation_flags(0x0800_0000);
        cmd.spawn().context("打开下载页面失败")?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .context("打开下载页面失败")?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .context("打开下载页面失败（未找到 xdg-open）")?;
    }
    Ok(())
}

/// 启动安装程序。
/// - Windows：生成一个隐藏的 PowerShell 等待脚本，待当前进程退出后运行 .exe 安装包；
///   调用方随后应立即关闭应用。
/// - Ubuntu/Linux：调用 `xdg-open` 打开 .deb 安装包（系统软件管理器），失败时回退到 pkexec 安装。
pub fn launch_installer(installer: &Path, kind: InstallerKind) -> Result<()> {
    match kind {
        InstallerKind::Exe => launch_exe_after_exit(installer),
        InstallerKind::Deb => launch_deb(installer),
    }
}

#[cfg(target_os = "windows")]
fn launch_exe_after_exit(installer: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let dir = installer.parent().context("安装包路径无效")?;
    let script = dir.join("run-installer.ps1");
    let content = r#"param(
  [Parameter(Mandatory=$true)][int]$WaitPid,
  [Parameter(Mandatory=$true)][string]$Installer
)
$deadline = (Get-Date).AddSeconds(60)
while ((Get-Process -Id $WaitPid -ErrorAction SilentlyContinue) -and ((Get-Date) -lt $deadline)) {
  Start-Sleep -Milliseconds 200
}
Start-Sleep -Milliseconds 500
Start-Process -FilePath $Installer
"#;
    fs::write(&script, content).context("写入安装启动脚本失败")?;
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-WindowStyle")
        .arg("Hidden")
        .arg("-File")
        .arg(&script)
        .arg("-WaitPid")
        .arg(std::process::id().to_string())
        .arg("-Installer")
        .arg(installer);
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    cmd.current_dir(dir);
    cmd.creation_flags(0x0800_0000);
    cmd.spawn().context("启动 EXE 安装程序失败")?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn launch_exe_after_exit(_installer: &Path) -> Result<()> {
    bail!("当前平台不支持 EXE 安装包")
}

#[cfg(target_os = "linux")]
fn launch_deb(installer: &Path) -> Result<()> {
    match std::process::Command::new("xdg-open").arg(installer).spawn() {
        Ok(_) => Ok(()),
        Err(_) => {
            // 回退：直接通过 PolicyKit 安装（桌面环境会弹出授权窗口）
            std::process::Command::new("pkexec")
                .arg("apt-get")
                .arg("install")
                .arg("-y")
                .arg(installer)
                .spawn()
                .context("未找到 xdg-open / pkexec，无法打开 DEB 安装包")?;
            Ok(())
        }
    }
}

#[cfg(target_os = "windows")]
fn launch_deb(_installer: &Path) -> Result<()> {
    bail!("当前平台不支持 DEB 安装包")
}

#[cfg(target_os = "macos")]
fn launch_deb(_installer: &Path) -> Result<()> {
    bail!("当前平台不支持 DEB 安装包")
}

#[cfg(all(unix, not(target_os = "linux"), not(target_os = "macos")))]
fn launch_deb(_installer: &Path) -> Result<()> {
    bail!("当前平台不支持 DEB 安装包")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_manifest() -> UpdateManifest {
        let mut assets = HashMap::new();
        assets.insert(
            "windows-x64".to_string(),
            UpdateAsset {
                url: "https://example.com/TVRust_1.0.2_x64-setup.exe".into(),
                size: Some(123),
            },
        );
        assets.insert(
            "linux-x64".to_string(),
            UpdateAsset {
                url: "https://example.com/TVRust_1.0.2_amd64.deb".into(),
                size: Some(456),
            },
        );
        UpdateManifest {
            version: "v1.0.2".into(),
            notes: "test".into(),
            page_url: "https://example.com/releases/tag/v1.0.2".into(),
            assets,
        }
    }

    #[test]
    fn normalizes_versions() {
        assert_eq!(normalize_version("v1.0.2"), "1.0.2");
        assert_eq!(normalize_version("1.0.2"), "1.0.2");
        assert!(parse_version("v1.0.2").is_ok());
    }

    #[test]
    fn parses_assets_and_selects_platform() {
        let info = info_from_manifest(sample_manifest()).unwrap();
        assert_eq!(info.version, "1.0.2");
        assert_eq!(info.page_url, "https://example.com/releases/tag/v1.0.2");
        if cfg!(any(target_os = "windows", target_os = "linux")) {
            assert!(info.asset.is_some());
        }
    }

    #[test]
    fn unknown_platform_has_no_asset() {
        let mut m = sample_manifest();
        m.assets.clear();
        m.page_url = String::new();
        let info = info_from_manifest(m).unwrap();
        assert!(info.asset.is_none());
        assert_eq!(info.page_url, DEFAULT_RELEASE_PAGE);
    }

    #[test]
    fn github_urls_get_mirror_candidates() {
        let gh = "https://github.com/lushunming/TV-rust/releases/download/v1.0.2/TVRust_1.0.2_x64-setup.exe";
        let candidates = mirror_url_candidates(gh);
        assert_eq!(candidates.len(), MIRRORS.len() + 1);
        assert_eq!(candidates.last().unwrap().0, "direct");
        assert!(candidates[0].1.contains("https://github.com/"));

        let local = "http://127.0.0.1:8765/pkg.exe";
        let candidates = mirror_url_candidates(local);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].0, "direct");
    }

    #[test]
    fn avoids_bad_file_names() {
        assert_eq!(
            safe_file_name("https://example.com/a/TVRust_1.0.2_x64-setup.exe?x=1"),
            "TVRust_1.0.2_x64-setup.exe"
        );
        assert_eq!(safe_file_name("https://example.com/"), "TVRust-installer.exe");
        assert!(installer_kind_from_filename("x.zip").is_err());
        assert_eq!(
            installer_kind_from_filename("a.exe").unwrap(),
            InstallerKind::Exe
        );
        assert_eq!(
            installer_kind_from_filename("a.deb").unwrap(),
            InstallerKind::Deb
        );
    }

    #[test]
    fn downloads_and_verifies_installer() {
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;

        #[cfg(target_os = "windows")]
        let file_name = "TVRust_1.0.2_x64-setup.exe";
        #[cfg(not(target_os = "windows"))]
        let file_name = "TVRust_1.0.2_amd64.deb";
        let payload = b"fake-installer-payload".to_vec();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let body = payload.clone();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut req = [0u8; 1024];
            let _ = stream.read(&mut req);
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(header.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
        });
        let asset = UpdateAsset {
            url: format!("http://127.0.0.1:{port}/{file_name}"),
            size: Some(payload.len() as u64),
        };
        let tmp = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let stages = std::sync::Mutex::new(Vec::<String>::new());
        let progress = |s: UpdateState| {
            let name = match s {
                UpdateState::Downloading { .. } => "downloading",
                UpdateState::Verifying { .. } => "verifying",
                _ => "other",
            };
            stages.lock().unwrap().push(name.to_string());
        };
        let (path, kind) =
            download_installer_to("1.0.2", &asset, &cancel, &progress, tmp.path()).unwrap();
        server.join().unwrap();
        assert_eq!(root_file_name(&path), file_name);
        #[cfg(target_os = "windows")]
        assert_eq!(kind, InstallerKind::Exe);
        #[cfg(not(target_os = "windows"))]
        assert_eq!(kind, InstallerKind::Deb);
        assert_eq!(fs::read(&path).unwrap(), payload);
        let st = stages.lock().unwrap().clone();
        assert!(st.iter().any(|s| s == "verifying"));
    }

    fn root_file_name(path: &Path) -> String {
        path.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}
