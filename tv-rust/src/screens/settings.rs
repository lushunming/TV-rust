//! 设置页：配置源管理 + 播放器配置 + 宿主(spider-host)配置

use crate::app::TVApp;
use crate::core::updater::{InstallerKind, UpdateState};
use crate::theme::{self, ACCENT, DANGER, TEXT, TEXT_DIM, TEXT_FAINT};
use egui::{RichText, ScrollArea, Stroke};

#[derive(Default)]
pub struct SettingsPageState {
    pub new_source: String,
    pub player_path_edit: String,
    pub java_path_edit: String,
    pub host_jar_edit: String,
    pub update_url_edit: String,
    pub detected: Vec<crate::core::settings::DetectedPlayer>,
    pub dirty: bool,
}

impl TVApp {
    pub fn ui_settings(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::symmetric(20, 12)),
            )
            .show(ctx, |ui| {
                theme::paint_backdrop(ui);
                ScrollArea::vertical()
                    .id_salt("settings_scroll")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add_space(4.0);
                    ui.label(RichText::new("设置").color(TEXT).size(24.0).strong());
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("管理站点配置、播放器与爬虫宿主")
                            .color(TEXT_DIM)
                            .size(13.0),
                    );
                    ui.add_space(14.0);

                    // ---------- 配置源 ----------
                    theme::card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        theme::section_header(
                            ui,
                            "站点配置",
                            Some("支持 http(s) URL、本地文件路径或直接粘贴 JSON 配置（FongMi 格式）。配置切换后自动加载。"),
                        );
                        ui.add_space(8.0);
                        let sources = self.settings.config_sources.clone();
                        if sources.is_empty() {
                            ui.label(RichText::new("尚未添加配置源").color(TEXT_FAINT).size(12.5));
                            ui.add_space(4.0);
                        }
                        for (i, src) in sources.iter().enumerate() {
                            let active = self.settings.active_source == Some(i);
                            egui::Frame::new()
                                .fill(theme::INPUT_BG)
                                .stroke(Stroke::new(1.0, theme::BORDER_SOFT))
                                .corner_radius(10)
                                .inner_margin(egui::Margin::symmetric(12, 7))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let resp = ui.radio(
                                            active,
                                            RichText::new(trunc(src, 76))
                                                .color(if active { TEXT } else { TEXT_DIM })
                                                .size(13.0),
                                        );
                                        if resp.clicked() {
                                            self.settings.active_source = Some(i);
                                            self.settings.save();
                                            self.request_load_config();
                                        }
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if theme::button(ui, "删除", theme::ButtonKind::Danger).clicked() {
                                                    self.settings.config_sources.remove(i);
                                                    if self.settings.active_source == Some(i) {
                                                        self.settings.active_source = None;
                                                    }
                                                    self.settings.save();
                                                    self.toast("已删除配置源");
                                                }
                                                if active {
                                                    theme::status_chip(ui, "当前使用", theme::GREEN);
                                                } else if theme::button(ui, "使用", theme::ButtonKind::Soft).clicked() {
                                                    self.settings.active_source = Some(i);
                                                    self.settings.save();
                                                    self.request_load_config();
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(6.0);
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let edit_w = (ui.available_width() - 136.0).max(200.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.settings_page.new_source)
                                    .hint_text("输入配置 URL / 文件路径 / JSON")
                                    .desired_width(edit_w)
                                    .margin(egui::Margin::symmetric(10, 7)),
                            );
                            let enter = resp.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if theme::button(ui, "添加并加载", theme::ButtonKind::Primary).clicked() || enter {
                                let s = self.settings_page.new_source.trim().to_string();
                                if !s.is_empty() {
                                    self.settings.config_sources.push(s);
                                    let idx = self.settings.config_sources.len() - 1;
                                    self.settings.active_source = Some(idx);
                                    self.settings.save();
                                    self.settings_page.new_source.clear();
                                    self.request_load_config();
                                }
                            }
                        });
                    });

                    ui.add_space(16.0);

                    // ---------- 播放器 ----------
                    theme::card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        theme::section_header(
                            ui,
                            "播放器",
                            Some(
                                "默认使用内置播放器（libmpv 原生渲染，窗口内播放，无需额外配置）。\n\
若偏好 vlc、mpv、MPC-HC 等外部播放器，可在下方填写路径；\n\
填写后播放将优先使用外部播放器，留空则继续使用内置播放器。",
                            ),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("外部播放器路径").color(TEXT_DIM).size(12.5));
                            let edit_w = (ui.available_width() - 120.0).max(220.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.settings_page.player_path_edit)
                                    .hint_text("留空则使用内置播放器")
                                    .desired_width(edit_w)
                                    .margin(egui::Margin::symmetric(10, 7)),
                            );
                            if resp.changed() || resp.lost_focus() {
                                self.settings.player_path =
                                    self.settings_page.player_path_edit.trim().to_string();
                                self.settings.save();
                            }
                            if theme::button(ui, "自动探测", theme::ButtonKind::Soft).clicked() {
                                self.settings_page.detected = crate::core::settings::detect_players();
                                if let Some(first) = self.settings_page.detected.first() {
                                    self.settings_page.player_path_edit = first.path.clone();
                                    self.settings.player_path = first.path.clone();
                                    self.settings.save();
                                    self.toast(format!("已找到外部播放器: {} ({})", first.kind, first.path));
                                } else {
                                    self.toast("未找到外部播放器，请手动填写路径");
                                }
                            }
                        });
                        if !self.settings_page.detected.is_empty() {
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("探测到的播放器").color(TEXT_FAINT).size(11.5));
                                for d in self.settings_page.detected.clone() {
                                    let selected = self.settings_page.player_path_edit == d.path;
                                    let label = RichText::new(format!("{} ({})", d.kind, trunc(&d.path, 40)))
                                        .color(if selected { ACCENT } else { TEXT_DIM })
                                        .size(11.5);
                                    if ui.selectable_label(selected, label).clicked() {
                                        self.settings_page.player_path_edit = d.path.clone();
                                        self.settings.player_path = d.path.clone();
                                        self.settings.save();
                                    }
                                }
                            });
                        }
                        ui.add_space(4.0);
                        let hint = if self.settings.player_path.trim().is_empty() {
                            "当前使用内置播放器（libmpv）".to_string()
                        } else {
                            format!("当前将使用外部播放器: {}", self.settings.player_path)
                        };
                        ui.label(RichText::new(hint).color(TEXT_FAINT).size(11.5));

                        // ---------- 内置播放器组件（libmpv 按需下载）----------
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(10.0);
                        ui.label(RichText::new("内置播放器组件").color(TEXT).size(14.5).strong());
                        ui.add_space(2.0);
                        use crate::core::libmpv_install::InstallState;
                        let dl_state = self.libmpv_installer.state();

                        ui.horizontal(|ui| {
                            match crate::core::settings::detect_libmpv() {
                                Some(p) => {
                                    theme::status_chip(ui, "已就绪", theme::GREEN);
                                    ui.label(RichText::new(trunc(&p, 56)).color(TEXT_FAINT).size(11.0));
                                }
                                None => {
                                    ui.label(
                                        RichText::new("未安装（首次使用需下载，约 33 MB）")
                                            .color(TEXT_DIM)
                                            .size(12.0),
                                    );
                                }
                            }
                        });

                        match dl_state.clone() {
                            InstallState::Downloading { got, total } => {
                                let frac = if total > 0 {
                                    (got as f32 / total as f32).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::ProgressBar::new(frac)
                                            .desired_width(320.0)
                                            .text(format!(
                                                "{:.1} / {:.1} MB",
                                                got as f64 / 1e6,
                                                total as f64 / 1e6
                                            )),
                                    );
                                    if theme::button(ui, "取消", theme::ButtonKind::Ghost).clicked() {
                                        self.libmpv_installer.cancel();
                                    }
                                });
                            }
                            InstallState::Resolving | InstallState::Extracting => {
                                let text = if matches!(dl_state, InstallState::Resolving) {
                                    "正在获取下载地址…"
                                } else {
                                    "正在解包（约 118 MB，稍等）…"
                                };
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(RichText::new(text).color(TEXT_DIM).size(12.0));
                                });
                            }
                            _ => {
                                let installed = crate::core::settings::detect_libmpv().is_some();
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if !installed || matches!(dl_state, InstallState::Cancelled) {
                                        #[cfg(windows)]
                                        let btn_text = "下载内置播放器组件（约 33 MB）";
                                        #[cfg(not(windows))]
                                        let btn_text = "查看安装方法";
                                        let btn = theme::button(ui, btn_text, theme::ButtonKind::Soft);
                                        if btn.clicked() {
                                            let ctx = ui.ctx().clone();
                                            self.libmpv_installer.start(&ctx);
                                        }
                                    }
                                    if matches!(dl_state, InstallState::Cancelled) {
                                        ui.label(RichText::new("已取消").color(TEXT_DIM).size(11.5));
                                    }
                                });
                            }
                        }

                        match &dl_state {
                            InstallState::Done(p) => {
                                ui.label(
                                    RichText::new(format!("安装完成: {}", trunc(p, 60)))
                                        .color(ACCENT)
                                        .size(11.0),
                                );
                            }
                            InstallState::Failed(e) => {
                                ui.label(
                                    RichText::new(format!("下载失败: {}", trunc(e, 100)))
                                        .color(DANGER)
                                        .size(11.5),
                                );
                                ui.label(
                                    RichText::new("可稍后重试；或手动下载 mpv-dev-x86_64-*.7z 解压后把 mpv-2.dll 放到 exe 同级目录")
                                        .color(TEXT_DIM)
                                        .size(11.0),
                                );
                            }
                            _ => {}
                        }
                    });

                    ui.add_space(16.0);

                    // ---------- 宿主 ----------
                    theme::card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        theme::section_header(
                            ui,
                            "spider-host 宿主（Java 爬虫）",
                            Some("Rust UI 通过子进程 spider-host.jar 调用 Java 爬虫。jar 由 gradlew :spider-host:fatJar 构建。"),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Java 路径").color(TEXT_DIM).size(12.5));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings_page.java_path_edit)
                                    .hint_text("java")
                                    .desired_width((ui.available_width() - 20.0).max(200.0))
                                    .margin(egui::Margin::symmetric(10, 7)),
                            );
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Jar 路径").color(TEXT_DIM).size(12.5));
                            let edit_w = (ui.available_width() - 120.0).max(200.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings_page.host_jar_edit)
                                    .hint_text("spider-host-all.jar 路径")
                                    .desired_width(edit_w)
                                    .margin(egui::Margin::symmetric(10, 7)),
                            );
                            if theme::button(ui, "自动探测", theme::ButtonKind::Soft).clicked() {
                                if let Some(p) = crate::core::settings::autodetect_host_jar() {
                                    self.settings_page.host_jar_edit =
                                        p.to_string_lossy().to_string();
                                    self.settings_page.dirty = true;
                                } else {
                                    self.toast("未找到 spider-host-all.jar，请手动填写");
                                }
                            }
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            match &self.host_status {
                                crate::app::HostStatus::Starting => {
                                    theme::status_chip(ui, "宿主启动中…", TEXT_DIM);
                                }
                                crate::app::HostStatus::Ready(info) => {
                                    theme::status_chip(ui, info, ACCENT);
                                }
                                crate::app::HostStatus::Failed(e) => {
                                    theme::status_chip(ui, e, DANGER);
                                }
                            }
                            if theme::button(ui, "重启宿主", theme::ButtonKind::Ghost).clicked() {
                                self.restart_host();
                            }
                        });
                    });

                    ui.add_space(16.0);

                    // ---------- 诊断日志 ----------
                    theme::card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        theme::section_header(
                            ui,
                            "诊断日志",
                            Some("遇到问题时先把日志发出来：程序日志、宿主日志、播放器输出都在缓存目录下。"),
                        );
                        ui.add_space(8.0);
                        let log_dir = crate::core::paths::rust_data();
                        egui::Frame::new()
                            .fill(theme::INPUT_BG)
                            .stroke(Stroke::new(1.0, theme::BORDER_SOFT))
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(12, 7))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new(format!("目录: {}", log_dir.display()))
                                        .color(TEXT_DIM)
                                        .size(11.5),
                                );
                            });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if theme::button(ui, "打开日志目录", theme::ButtonKind::Ghost).clicked() {
                                open_path(&log_dir);
                            }
                            let player_log = crate::core::paths::player_log();
                            if theme::button(ui, "打开 playerLog", theme::ButtonKind::Ghost)
                                .clicked()
                            {
                                open_path(&player_log);
                            }
                        });
                    });

                    ui.add_space(16.0);

                    // ---------- 软件更新 ----------
                    theme::card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        theme::section_header(
                            ui,
                            "软件更新",
                            Some("从更新源检查新版本，下载安装包后按平台启动安装程序（Windows EXE / Ubuntu DEB）；其他平台打开发布页。"),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "当前版本  v{}",
                                    env!("CARGO_PKG_VERSION")
                                ))
                                .color(TEXT)
                                .size(13.5)
                                .strong(),
                            );
                            ui.add_space(10.0);
                            if ui
                                .checkbox(
                                    &mut self.settings.update_auto_check,
                                    RichText::new("启动时自动检查").size(12.5),
                                )
                                .changed()
                            {
                                self.settings.save();
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("更新源").color(TEXT_DIM).size(12.5));
                            let edit_w = (ui.available_width() - 20.0).max(220.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.settings_page.update_url_edit)
                                    .hint_text("latest.json 地址")
                                    .desired_width(edit_w)
                                    .margin(egui::Margin::symmetric(10, 7)),
                            );
                            if resp.lost_focus() {
                                let u = self.settings_page.update_url_edit.trim().to_string();
                                if self.settings.update_feed_url != u {
                                    self.settings.update_feed_url = u;
                                    self.settings.save();
                                }
                            }
                        });
                        ui.add_space(8.0);

                        let state = self.updater.state();
                        match state.clone() {
                            UpdateState::Idle => {
                                ui.label(
                                    RichText::new("尚未检查更新").color(TEXT_FAINT).size(12.0),
                                );
                            }
                            UpdateState::Checking => {
                                ui.horizontal(|ui| {
                                    ui.add(egui::Spinner::new().size(15.0));
                                    ui.label(RichText::new("正在检查更新…").color(TEXT_DIM).size(12.5));
                                });
                            }
                            UpdateState::UpToDate { current, latest } => {
                                ui.horizontal(|ui| {
                                    theme::status_chip(ui, "已是最新版本", theme::GREEN);
                                    ui.label(
                                        RichText::new(format!(
                                            "当前 v{current} · 最新 v{latest}"
                                        ))
                                        .color(TEXT_FAINT)
                                        .size(11.5),
                                    );
                                });
                            }
                            UpdateState::Available(info) => {
                                ui.horizontal(|ui| {
                                    theme::status_chip(
                                        ui,
                                        &format!("发现新版本 {}", info.display_version()),
                                        theme::GOLD,
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "当前 v{}",
                                            env!("CARGO_PKG_VERSION")
                                        ))
                                        .color(TEXT_FAINT)
                                        .size(11.5),
                                    );
                                });
                                if !info.notes.trim().is_empty() {
                                    ui.add_space(6.0);
                                    egui::Frame::new()
                                        .fill(theme::INPUT_BG)
                                        .stroke(Stroke::new(1.0, theme::BORDER_SOFT))
                                        .corner_radius(9)
                                        .inner_margin(egui::Margin::symmetric(12, 8))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.label(
                                                RichText::new(info.notes.trim())
                                                    .color(TEXT_DIM)
                                                    .size(12.0),
                                            );
                                        });
                                }
                                ui.add_space(8.0);
                                if info.asset.is_some() {
                                    let btn_text = if info
                                        .asset
                                        .as_ref()
                                        .map(|a| a.url.to_ascii_lowercase().ends_with(".deb"))
                                        .unwrap_or(false)
                                    {
                                        "下载 DEB 安装包"
                                    } else {
                                        "下载 EXE 安装包"
                                    };
                                    ui.horizontal(|ui| {
                                        if theme::button(
                                            ui,
                                            btn_text,
                                            theme::ButtonKind::Primary,
                                        )
                                        .clicked()
                                        {
                                            let ctx = ui.ctx().clone();
                                            self.updater.download(info.clone(), &ctx);
                                        }
                                    });
                                } else {
                                    ui.label(
                                        RichText::new(format!(
                                            "当前平台（{}）没有自动安装包，请前往发布页下载",
                                            crate::core::updater::platform_key()
                                        ))
                                        .color(TEXT_DIM)
                                        .size(12.0),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(&info.page_url)
                                            .color(TEXT_FAINT)
                                            .size(11.0),
                                    );
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        if theme::button(
                                            ui,
                                            "打开发布页",
                                            theme::ButtonKind::Primary,
                                        )
                                        .clicked()
                                        {
                                            if let Err(e) = crate::core::updater::open_url(&info.page_url) {
                                                self.toast(format!("打开页面失败: {e:#}"));
                                            }
                                        }
                                    });
                                }
                            }
                            UpdateState::Downloading {
                                version,
                                got,
                                total,
                            } => {
                                ui.horizontal(|ui| {
                                    let frac = if total > 0 {
                                        (got as f32 / total as f32).clamp(0.0, 1.0)
                                    } else {
                                        0.0
                                    };
                                    let text = if total > 0 {
                                        format!(
                                            "v{version}  {:.1} / {:.1} MB",
                                            got as f64 / 1e6,
                                            total as f64 / 1e6
                                        )
                                    } else {
                                        format!("v{version}  {:.1} MB", got as f64 / 1e6)
                                    };
                                    ui.add(
                                        egui::ProgressBar::new(frac)
                                            .desired_width(360.0)
                                            .text(text),
                                    );
                                    if theme::button(ui, "取消", theme::ButtonKind::Ghost).clicked() {
                                        self.updater.cancel();
                                    }
                                });
                            }
                            UpdateState::Verifying { version } => {
                                ui.horizontal(|ui| {
                                    ui.add(egui::Spinner::new().size(15.0));
                                    ui.label(
                                        RichText::new(format!(
                                            "正在完成 v{version} 安装包下载…"
                                        ))
                                        .color(TEXT_DIM)
                                        .size(12.5),
                                    );
                                });
                            }
                            UpdateState::Ready { version, installer, kind } => {
                                ui.horizontal(|ui| {
                                    theme::status_chip(
                                        ui,
                                        &format!("v{version} 安装包已就绪"),
                                        theme::GREEN,
                                    );
                                    ui.label(
                                        RichText::new(kind.label())
                                            .color(TEXT_DIM)
                                            .size(12.0),
                                    );
                                });
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(format!("安装包: {}", installer.display()))
                                        .color(TEXT_FAINT)
                                        .size(11.0),
                                );
                                ui.add_space(8.0);
                                let (btn_label, hint) = match kind {
                                    InstallerKind::Exe => (
                                        "立即安装更新",
                                        "将退出应用并启动 EXE 安装程序",
                                    ),
                                    InstallerKind::Deb => (
                                        "运行 DEB 安装程序",
                                        "将打开系统安装器，安装完成后请手动重启应用",
                                    ),
                                };
                                ui.horizontal(|ui| {
                                    if theme::button(
                                        ui,
                                        btn_label,
                                        theme::ButtonKind::Primary,
                                    )
                                    .clicked()
                                    {
                                        let ctx = ui.ctx().clone();
                                        self.install_update_and_exit(&ctx);
                                    }
                                    ui.label(
                                        RichText::new(hint)
                                            .color(TEXT_FAINT)
                                            .size(11.0),
                                    );
                                });
                            }
                            UpdateState::Failed(e) => {
                                ui.label(
                                    RichText::new(trunc(&e, 180)).color(DANGER).size(12.0),
                                );
                            }
                            UpdateState::Cancelled => {
                                ui.label(
                                    RichText::new("已取消下载").color(TEXT_DIM).size(12.0),
                                );
                            }
                        }
                        ui.add_space(8.0);
                        let busy = state.is_busy();
                        ui.horizontal(|ui| {
                            if !busy
                                && theme::button(ui, "检查更新", theme::ButtonKind::Ghost).clicked()
                            {
                                let url = self.settings_page.update_url_edit.trim().to_string();
                                self.settings.update_feed_url = url.clone();
                                self.settings.save();
                                if url.is_empty() {
                                    self.toast("请先填写更新源地址");
                                } else {
                                    let ctx = ui.ctx().clone();
                                    self.updater.check(url, &ctx, false);
                                }
                            }
                            if matches!(
                                state,
                                UpdateState::UpToDate { .. }
                                    | UpdateState::Failed(_)
                                    | UpdateState::Cancelled
                            ) {
                                ui.label(
                                    RichText::new("更新会保留用户数据（设置/历史/配置缓存不受影响）")
                                        .color(TEXT_FAINT)
                                        .size(11.0),
                                );
                            }
                        });
                    });

                    ui.add_space(16.0);

                    // ---------- 保存 ----------
                    ui.horizontal(|ui| {
                        if theme::button(ui, "保存设置", theme::ButtonKind::Primary).clicked() {
                            self.apply_settings_edits();
                        }
                        if self.settings_page.dirty {
                            ui.label(RichText::new("有未保存的修改").color(theme::GOLD).size(12.5));
                        }
                    });
                    ui.add_space(18.0);
                });
            });
    }
}

fn trunc(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let t: String = s.chars().take(max).collect();
        format!("{}…", t)
    }
}

/// 在资源管理器中打开目录（或文件的默认打开方式）
fn open_path(path: &std::path::Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}
