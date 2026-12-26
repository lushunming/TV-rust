//! 首页：站源选择 + 分类 + 筛选 + 海报网格 + 分页

use crate::app::{Screen, TVApp};
use crate::core::models::{Filter, Type, Vod};
use crate::theme::{self, ACCENT, BORDER, BORDER_SOFT, CARD, GOLD, INPUT_BG, TEXT, TEXT_DIM, TEXT_FAINT};
use egui::{Align2, Color32, CursorIcon, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Vec2};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct HomeState {
    pub site_key: Option<String>,
    pub site_name: String,
    pub types: Vec<Type>,
    pub selected_type: usize,
    /// tid -> 筛选组列表
    pub filters: std::collections::HashMap<String, Vec<Filter>>,
    /// filter.key -> 选中的 value.v
    pub choice: std::collections::HashMap<String, String>,
    pub vods: Vec<Vod>,
    pub page: i32,
    pub pagecount: i32,
    pub loading: bool,
    /// 正在追加下一页（滚动加载）
    pub loading_more: bool,
    /// 已经到底（没有下一页或下一页为空）
    pub no_more: bool,
    /// 站源下拉框内部的搜索词（不持久化）
    pub site_filter: String,
    /// 筛选面板是否展开
    pub filter_open: bool,
}

impl HomeState {
    pub fn reset(&mut self) {
        self.site_key = None;
        self.site_name.clear();
        self.types.clear();
        self.selected_type = 0;
        self.filters.clear();
        self.choice.clear();
        self.vods.clear();
        self.page = 1;
        self.pagecount = 1;
        self.loading = false;
        self.loading_more = false;
        self.no_more = false;
        self.site_filter.clear();
        self.filter_open = false;
    }
}

impl TVApp {
    pub fn ui_home(&mut self, ctx: &egui::Context) {
        self.tick_hot_prompt(ctx);
        egui::TopBottomPanel::top("home_sites")
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::symmetric(20, 10)),
            )
            .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let Some(config) = self.config.clone() else {
                    ui.label(RichText::new("请先在设置页添加并加载配置").color(TEXT_DIM));
                    ui.add_space(6.0);
                    return;
                };

                ui.label(RichText::new("站源").color(TEXT_DIM).size(12.5));

                let current = self
                    .home
                    .site_key
                    .as_deref()
                    .and_then(|k| config.sites.iter().find(|s| s.key == k))
                    .map(|s| s.name.clone())
                    .unwrap_or_default();

                let mut picked: Option<crate::core::models::Site> = None;
                let combo_text = if current.is_empty() {
                    RichText::new("选择站源").color(TEXT_DIM)
                } else {
                    RichText::new(current.clone()).color(ACCENT).strong()
                };

                egui::ComboBox::from_id_salt("site_combo")
                    .width(240.0)
                    .selected_text(combo_text)
                    .show_ui(ui, |ui| {
                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.home.site_filter)
                                .hint_text("搜索站点名称 / key / 类型")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(6.0);
                        ui.separator();

                        let needle = self.home.site_filter.trim().to_lowercase();
                        let mut shown = 0usize;
                        egui::ScrollArea::vertical()
                            .id_salt("site_combo_scroll")
                            .max_height(320.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                for site in &config.sites {
                                    if !needle.is_empty() {
                                        let hay = format!("{} {} {}", site.name, site.key, site.api).to_lowercase();
                                        if !hay.contains(&needle) {
                                            continue;
                                        }
                                    }
                                    shown += 1;
                                    let selected = self.home.site_key.as_deref() == Some(site.key.as_str());
                                    let text = if selected {
                                        RichText::new(&site.name).color(ACCENT).strong()
                                    } else {
                                        RichText::new(&site.name).color(TEXT)
                                    };
                                    let resp = ui.add_sized(
                                        [ui.available_width(), 28.0],
                                        egui::Button::selectable(selected, text).frame_when_inactive(false),
                                    );
                                    if resp.clicked() {
                                        picked = Some(site.clone());
                                        ui.close();
                                    }
                                }
                                if shown == 0 {
                                    ui.add_space(4.0);
                                    ui.label(RichText::new("没有匹配的站点").color(TEXT_DIM).size(12.0));
                                }
                            });
                    });

                if let Some(site) = picked {
                    self.home.site_filter.clear();
                    self.select_site(site);
                }

                ui.add_space(10.0);
                if let Some(site) = config.sites.iter().find(|s| Some(s.key.as_str()) == self.home.site_key.as_deref()) {
                    let kind = site.api.trim_start_matches("csp_").to_string();
                    if !kind.is_empty() {
                        ui.label(RichText::new(kind).color(TEXT_FAINT).size(12.0));
                    }
                }

                ui.add_space(12.0);
                if self.hot_prompt_pill(ui).clicked() {
                    self.screen = Screen::Search;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{} 个站点", config.sites.len()))
                            .color(TEXT_FAINT)
                            .size(12.0),
                    );
                });
            });
        });

        let mut clicked_type: Option<usize> = None;
        egui::TopBottomPanel::top("home_types")
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::symmetric(20, 4)),
            )
            .show(ctx, |ui| {
                ScrollArea::horizontal().id_salt("home_types_scroll").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (i, t) in self.home.types.iter().enumerate() {
                            let selected = self.home.selected_type == i;
                            if theme::chip(ui, &t.type_name, selected).clicked() {
                                clicked_type = Some(i);
                            }
                        }
                    });
                });
            });
        if let Some(i) = clicked_type {
            self.select_category(i);
        }

        // 筛选行
        let active_tid = self
            .home
            .types
            .get(self.home.selected_type)
            .map(|t| t.type_id.clone())
            .unwrap_or_default();
        let filters = self.home.filters.get(&active_tid).cloned().unwrap_or_default();
        if !filters.is_empty() {
            egui::TopBottomPanel::top("home_filters")
                .frame(
                    egui::Frame::new()
                        .fill(theme::BG)
                        .inner_margin(egui::Margin::symmetric(20, 2)),
                )
                .show(ctx, |ui| {
                    let arrow = if self.home.filter_open { "▾ 收起筛选" } else { "▸ 筛选" };
                    if theme::button(ui, arrow, theme::ButtonKind::Ghost).clicked() {
                        self.home.filter_open = !self.home.filter_open;
                    }
                    if self.home.filter_open {
                        ui.add_space(4.0);
                        theme::card_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for f in &filters {
                                ui.horizontal_wrapped(|ui| {
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(f.name.clone().unwrap_or_default())
                                            .color(TEXT_DIM)
                                            .size(12.0),
                                    );
                                    for v in &f.value {
                                        let key = f.key.clone().unwrap_or_default();
                                        let val = v.v.clone().unwrap_or_default();
                                        let selected = self
                                            .home
                                            .choice
                                            .get(&key)
                                            .map(|c| c == &val)
                                            .unwrap_or(false);
                                        if theme::chip(ui, &v.n.clone().unwrap_or_default(), selected).clicked() {
                                            if selected {
                                                self.home.choice.remove(&key);
                                            } else {
                                                self.home.choice.insert(key.clone(), val);
                                            }
                                            self.select_category(self.home.selected_type);
                                        }
                                    }
                                });
                            }
                        });
                        ui.add_space(4.0);
                    }
                });
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::symmetric(20, 10)),
            )
            .show(ctx, |ui| {
                theme::paint_backdrop(ui);
                if self.home.loading && self.home.vods.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add(egui::Spinner::new().size(30.0));
                            ui.add_space(10.0);
                            ui.label(RichText::new("正在加载内容…").color(TEXT_DIM));
                        });
                    });
                    return;
                }
                let vods = self.home.vods.clone();
                if vods.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("✦").color(TEXT_FAINT).size(34.0));
                            ui.add_space(8.0);
                            ui.label(RichText::new("暂无内容").color(TEXT_DIM).size(15.0));
                        });
                    });
                    return;
                }
                let mut want_more = false;
                ScrollArea::vertical()
                    .id_salt("home_scroll")
                    .auto_shrink(false)
                    .show_viewport(ui, |ui, viewport| {
                    let cell_w = 154.0;
                    let gap = 14.0;
                    let cols = ((ui.available_width() / (cell_w + gap)).floor() as usize).max(1);
                    let site_key = self.home.site_key.clone().unwrap_or_default();
                    let chunks: Vec<&[Vod]> = vods.chunks(cols).collect();
                    egui::Grid::new("home_grid").spacing([gap as f32, 20.0]).show(ui, |ui| {
                    for chunk in chunks {
                        for vod in chunk {
                            ui.vertical(|ui| {
                                let resp = self.poster_cell(ui, &vod.vod_pic, &vod.vod_name, &vod.vod_remarks, cell_w, &site_key);
                                if resp.clicked() && !site_key.is_empty() {
                                    self.open_detail(site_key.clone(), vod.vod_id.clone());
                                }
                            });
                        }
                        ui.end_row();
                    }
                });
                ui.add_space(14.0);
                // 底部状态 + 滚动加载
                if self.home.selected_type > 0 {
                    let total = self.home.vods.len();
                    ui.vertical_centered(|ui| {
                        if self.home.loading_more {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().size(14.0));
                                ui.label(RichText::new("加载中…").color(TEXT_DIM));
                            });
                        } else if self.home.no_more || self.home.page >= self.home.pagecount {
                            ui.label(RichText::new(format!("已全部加载 · 共 {total} 部")).color(TEXT_DIM).size(13.0));
                        } else {
                            ui.label(RichText::new("继续向下滚动加载更多").color(TEXT_DIM).size(13.0));
                        }
                    });
                    ui.add_space(12.0);
                }

                let has_more = !self.home.no_more && self.home.page < self.home.pagecount;
                if has_more && !self.home.loading && !self.home.loading_more {
                    let content_h = ui.min_rect().height();
                    let near_bottom = viewport.max.y + 280.0 >= content_h;
                    let scrolled = viewport.min.y > 0.5;
                    let short_content = content_h <= viewport.height() + 1.0;
                    if near_bottom && (scrolled || short_content) {
                        want_more = true;
                    }
                }
            });

                if want_more {
                    self.load_more_category();
                }
            });
    }

    /// 首页顶栏搜索框：轮播热搜标题作为提示（对齐原项目 `searchBarPrompt()`）
    pub fn hot_prompt_pill(&mut self, ui: &mut egui::Ui) -> egui::Response {
        let has_prompt = !self.hot.prompt.trim().is_empty();
        let text = if has_prompt {
            self.hot.prompt.clone()
        } else {
            "搜索影视剧、综艺、动漫…".to_string()
        };
        let width = (ui.available_width() * 0.42).clamp(240.0, 420.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::click());
        let hovered = resp.hovered();
        let painter = ui.painter_at(rect);

        let fill = if hovered { theme::CARD_HOVER } else { INPUT_BG };
        let stroke = Stroke::new(
            1.0,
            if hovered {
                Color32::from_rgba_unmultiplied(98, 182, 255, 130)
            } else {
                BORDER
            },
        );
        painter.rect(rect, 17.0, fill, stroke, StrokeKind::Inside);

        // 放大镜图标用矢量绘制，避免字体缺字
        let icon_center = Pos2::new(rect.left() + 18.0, rect.center().y);
        let icon_stroke = Stroke::new(1.5_f32, if hovered { ACCENT } else { TEXT_DIM });
        painter.circle_stroke(icon_center, 4.2, icon_stroke);
        painter.line_segment(
            [
                Pos2::new(icon_center.x + 3.0, icon_center.y + 3.0),
                Pos2::new(icon_center.x + 6.5, icon_center.y + 6.5),
            ],
            icon_stroke,
        );

        painter.text(
            Pos2::new(rect.left() + 36.0, rect.center().y),
            Align2::LEFT_CENTER,
            truncate_chars(&text, 20),
            FontId::proportional(13.0),
            if has_prompt { TEXT } else { TEXT_DIM },
        );
        resp.on_hover_cursor(CursorIcon::PointingHand)
    }

    /// 热搜轮播：首条 1.5s 后开始，每 2s 换一条（与原 Kotlin 实现同节奏）
    fn tick_hot_prompt(&mut self, ctx: &egui::Context) {
        if self.hot.items.is_empty() {
            return;
        }
        let now = Instant::now();
        if self.hot.prompt.trim().is_empty() || self.hot.next_at.is_none() {
            self.hot.idx = self.hot.idx.min(self.hot.items.len() - 1);
            self.hot.prompt = self.hot.items[self.hot.idx].title.clone();
            self.hot.next_at = Some(now + Duration::from_millis(1500));
        } else if let Some(next) = self.hot.next_at {
            if now >= next {
                self.hot.idx = (self.hot.idx + 1) % self.hot.items.len();
                self.hot.prompt = self.hot.items[self.hot.idx].title.clone();
                self.hot.next_at = Some(now + Duration::from_secs(2));
            }
        }
        if let Some(next) = self.hot.next_at {
            let wait = next.saturating_duration_since(Instant::now());
            ctx.request_repaint_after(wait.max(Duration::from_millis(50)));
        }
    }

    /// 海报单元：图 + 名称 + 备注；返回点击响应。site_key 用于取站点 header 拉图。
    pub fn poster_cell(
        &mut self,
        ui: &mut egui::Ui,
        pic: &str,
        name: &str,
        remarks: &str,
        w: f32,
        site_key: &str,
    ) -> egui::Response {
        let pic_h = w * 1.42;
        let text_h = 46.0;
        let size = Vec2::new(w, pic_h + text_h);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let hovered = resp.hovered();
        let painter = ui.painter_at(rect);

        let pic_rect = Rect::from_min_size(rect.min, Vec2::new(w, pic_h));
        // 卡片底与柔和描边
        painter.rect(
            pic_rect,
            10.0,
            if hovered { theme::CARD_HOVER } else { CARD },
            Stroke::new(1.0, BORDER_SOFT),
            StrokeKind::Inside,
        );

        let tex = if pic.is_empty() { None } else { self.poster_texture(pic, site_key) };
        match tex {
            Some(h) => {
                let inner = pic_rect.shrink(1.0);
                ui.put(
                    inner,
                    egui::Image::new(egui::load::SizedTexture::new(h.id(), inner.size()))
                        .corner_radius(10)
                        .fit_to_exact_size(inner.size()),
                );
            }
            None => {
                painter.text(
                    pic_rect.center(),
                    Align2::CENTER_CENTER,
                    "▶",
                    FontId::proportional(28.0),
                    TEXT_FAINT,
                );
            }
        }
        if hovered {
            painter.rect_stroke(
                pic_rect.expand(1.0),
                11.0,
                Stroke::new(1.5, Color32::from_rgba_unmultiplied(98, 182, 255, 190)),
                StrokeKind::Inside,
            );
            painter.rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(w, pic_h)),
                10.0,
                Color32::from_rgba_unmultiplied(98, 182, 255, 10),
            );
        }

        if !remarks.is_empty() {
            let font = FontId::proportional(11.0);
            let text_w = painter
                .layout_no_wrap(remarks.to_owned(), font.clone(), GOLD)
                .size()
                .x;
            let badge_w = (text_w + 14.0).min(w - 16.0);
            let badge_rect = Rect::from_min_size(
                Pos2::new(pic_rect.right() - badge_w - 7.0, pic_rect.top() + 7.0),
                Vec2::new(badge_w, 22.0),
            );
            painter.rect_filled(badge_rect, 6.0, Color32::from_rgba_unmultiplied(8, 13, 22, 205));
            painter.text(badge_rect.center(), Align2::CENTER_CENTER, remarks, font, GOLD);
        }

        let name_display = truncate_chars(name, 10);
        painter.text(
            Pos2::new(rect.min.x + 2.0, pic_rect.bottom() + 9.0),
            Align2::LEFT_TOP,
            name_display,
            FontId::proportional(14.5),
            if hovered { ACCENT } else { TEXT },
        );
        let resp = if hovered {
            resp.on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(RichText::new(name).color(TEXT))
        } else {
            resp
        };
        resp
    }
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let t: String = s.chars().take(max).collect();
        format!("{}…", t)
    }
}
