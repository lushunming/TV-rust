//! 详情页：影片信息 + 线路 + 选集 + 外部播放

use crate::app::TVApp;
use crate::core::models::Episode;
use crate::theme::{self, BORDER_SOFT, CARD, DANGER, TEXT, TEXT_DIM, TEXT_FAINT};
use egui::{RichText, ScrollArea, Stroke, StrokeKind, Vec2};

#[derive(Default)]
pub struct DetailState {
    pub site_key: String,
    pub vod: Option<crate::core::models::Vod>,
    pub flags: Vec<crate::core::models::Flag>,
    pub flag_idx: usize,
    pub ep_page: usize,
    pub loading: bool,
    pub playing: bool,
    pub error: Option<String>,
}

const EP_PAGE_SIZE: usize = 15;

impl TVApp {
    pub fn ui_detail(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("detail_top")
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::symmetric(20, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if theme::button(ui, "← 返回", theme::ButtonKind::Ghost).clicked() {
                        self.screen = self.detail_back;
                    }
                    ui.add_space(4.0);
                    if let Some(vod) = &self.detail.vod {
                        ui.label(RichText::new(&vod.vod_name).color(TEXT).size(21.0).strong());
                        if !vod.vod_remarks.is_empty() {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(&vod.vod_remarks)
                                    .color(theme::GOLD)
                                    .size(12.5),
                            );
                        }
                        if !vod.vod_year.is_empty() {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                theme::status_chip(ui, &vod.vod_year, theme::ACCENT);
                            });
                        }
                    } else {
                        ui.label(RichText::new("详情").color(TEXT).size(21.0).strong());
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::symmetric(20, 12)),
            )
            .show(ctx, |ui| {
                theme::paint_backdrop(ui);
                if self.detail.loading {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add(egui::Spinner::new().size(30.0));
                            ui.add_space(10.0);
                            ui.label(RichText::new("加载详情中…").color(TEXT_DIM));
                        });
                    });
                    return;
                }
                if let Some(err) = &self.detail.error {
                    ui.centered_and_justified(|ui| {
                        ui.label(RichText::new(err).color(DANGER).size(15.0));
                    });
                    return;
                }
                let Some(vod) = self.detail.vod.clone() else { return };
                let flags = self.detail.flags.clone();

                let avail = ui.available_size();
                let left_w = 214.0;
                let right_w = (avail.x - left_w - 24.0).max(280.0);
                ui.horizontal_top(|ui| {
                    // 左列：海报 + 元信息卡片
                    ui.allocate_ui(Vec2::new(left_w, avail.y), |ui| {
                        ui.vertical(|ui| {
                            self.poster_cell_static(ui, &vod.vod_pic, left_w);
                            ui.add_space(12.0);
                            theme::card_frame().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                meta_row(ui, "类型", &vod.type_name);
                                meta_row(ui, "年份", &vod.vod_year);
                                meta_row(ui, "地区", &vod.vod_area);
                                meta_row(ui, "备注", &vod.vod_remarks);
                            });
                        });
                    });
                    ui.add_space(4.0);
                    // 右列：简介 + 线路 + 选集
                    ui.allocate_ui_with_layout(
                        Vec2::new(right_w, avail.y),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            theme::card_frame().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ScrollArea::vertical()
                                    .id_salt("detail_scroll")
                                    .auto_shrink(false)
                                    .show(ui, |ui| {
                                    if !vod.vod_director.is_empty() || !vod.vod_actor.is_empty() {
                                        if !vod.vod_director.is_empty() {
                                            info_line(ui, "导演", &vod.vod_director);
                                        }
                                        if !vod.vod_actor.is_empty() {
                                            info_line(ui, "主演", &vod.vod_actor);
                                        }
                                    }
                                    if !vod.vod_content.is_empty() {
                                        ui.add_space(10.0);
                                        ui.label(
                                            RichText::new(clean_html(&vod.vod_content))
                                                .color(TEXT_DIM)
                                                .size(13.0),
                                        );
                                    }
                                    ui.add_space(12.0);
                                    ui.separator();
                                    ui.add_space(10.0);

                                    if flags.is_empty() {
                                        ui.label(RichText::new("无可用播放线路").color(TEXT_DIM));
                                        return;
                                    }
                                    // 线路 chips
                                    ui.label(RichText::new("播放线路").color(TEXT_FAINT).size(12.0));
                                    ui.add_space(2.0);
                                    ui.horizontal_wrapped(|ui| {
                                        for (i, f) in flags.iter().enumerate() {
                                            let selected = self.detail.flag_idx == i;
                                            if theme::chip(ui, &f.name, selected).clicked() {
                                                self.detail.flag_idx = i;
                                                self.detail.ep_page = 0;
                                            }
                                        }
                                    });
                                    ui.add_space(14.0);

                                    let Some(flag) = flags.get(self.detail.flag_idx) else { return };
                                    let total = flag.episodes.len();
                                    let pages = total.div_ceil(EP_PAGE_SIZE);
                                    let start = self.detail.ep_page.min(pages.saturating_sub(1)) * EP_PAGE_SIZE;
                                    let end = (start + EP_PAGE_SIZE).min(total);

                                    // 选集标题 + 分页
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("选集").color(TEXT).size(17.0).strong());
                                        ui.add_space(2.0);
                                        ui.label(
                                            RichText::new(format!("共 {} 集", total))
                                                .color(TEXT_DIM)
                                                .size(12.5),
                                        );
                                        if pages > 1 {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let can_next = self.detail.ep_page + 1 < pages;
                                                let can_prev = self.detail.ep_page > 0;
                                                if can_next {
                                                    if theme::button(ui, "→", theme::ButtonKind::Ghost).clicked() {
                                                        self.detail.ep_page += 1;
                                                    }
                                                } else {
                                                    ui.add_enabled(false, egui::Button::new("→"));
                                                }
                                                ui.label(
                                                    RichText::new(format!("{}/{}", self.detail.ep_page + 1, pages))
                                                        .color(TEXT_DIM)
                                                        .size(12.0),
                                                );
                                                if can_prev {
                                                    if theme::button(ui, "←", theme::ButtonKind::Ghost).clicked() {
                                                        self.detail.ep_page -= 1;
                                                    }
                                                } else {
                                                    ui.add_enabled(false, egui::Button::new("←"));
                                                }
                                            });
                                        }
                                    });
                                    ui.add_space(8.0);

                                    let eps: Vec<Episode> = flag.episodes[start..end].to_vec();
                                    let cols = ((ui.available_width() / (94.0 + 10.0)).floor() as usize).max(1);
                                    let chunks: Vec<&[Episode]> = eps.chunks(cols).collect();
                                    egui::Grid::new("ep_grid").spacing([10.0, 8.0]).show(ui, |ui| {
                                        for chunk in chunks {
                                            for ep in chunk {
                                                let resp = theme::button_fixed_width(
                                                    ui,
                                                    &ep.name,
                                                    theme::ButtonKind::Ghost,
                                                    94.0,
                                                )
                                                .on_hover_text(RichText::new(&ep.name).color(TEXT));
                                                if resp.clicked() {
                                                    self.play_episode(&flag.name, ep.clone());
                                                }
                                            }
                                            ui.end_row();
                                        }
                                    });

                                    if self.detail.playing {
                                        ui.add_space(10.0);
                                        ui.horizontal(|ui| {
                                            ui.add(egui::Spinner::new().size(14.0));
                                            ui.label(RichText::new("正在获取播放地址…").color(TEXT_DIM).size(12.5));
                                        });
                                    }
                                });
                            });
                        },
                    );
                });
            });
    }

    /// 不带名称的海报（详情页左列用）
    fn poster_cell_static(&mut self, ui: &mut egui::Ui, pic: &str, w: f32) {
        let h = w * 1.42;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect(
            rect,
            12.0,
            CARD,
            Stroke::new(1.0, BORDER_SOFT),
            StrokeKind::Inside,
        );
        let site_key = self.detail.site_key.clone();
        let tex = if pic.is_empty() { None } else { self.poster_texture(pic, &site_key) };
        match tex {
            Some(t) => {
                let inner = rect.shrink(1.0);
                ui.put(
                    inner,
                    egui::Image::new(egui::load::SizedTexture::new(t.id(), inner.size()))
                        .corner_radius(12)
                        .fit_to_exact_size(inner.size()),
                );
            }
            None => {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "▶",
                    egui::FontId::proportional(30.0),
                    TEXT_FAINT,
                );
            }
        };
    }
}

fn meta_row(ui: &mut egui::Ui, k: &str, v: &str) {
    if !v.is_empty() {
        ui.horizontal(|ui| {
            ui.label(RichText::new(k).color(TEXT_FAINT).size(12.0));
            ui.label(RichText::new(trunc(v, 16)).color(TEXT).size(12.5));
        });
    }
}

fn info_line(ui: &mut egui::Ui, k: &str, v: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(k).color(TEXT_FAINT).size(12.0));
        ui.label(RichText::new(v).color(TEXT_DIM).size(12.5));
    });
}

fn clean_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}

fn trunc(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let t: String = s.chars().take(max).collect();
        format!("{}…", t)
    }
}
