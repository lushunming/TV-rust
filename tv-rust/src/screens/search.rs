//! 搜索页：输入 + 分批搜索 + 结果流式追加

use crate::app::{AppEvent, TVApp};
use crate::core::hot::HotData;
use crate::core::models::Vod;
use crate::theme::{self, ACCENT, BORDER, BORDER_SOFT, CARD, CARD_HOVER, GOLD, INPUT_BG, TEXT, TEXT_DIM, TEXT_FAINT};
use egui::{Align2, Color32, FontId, Pos2, RichText, ScrollArea, Sense, Stroke, StrokeKind, Vec2};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct SearchHit {
    pub site_key: String,
    pub site_name: String,
    pub vod: Vod,
}

#[derive(Default)]
pub struct SearchState {
    pub input: String,
    pub query: String,
    pub results: Vec<SearchHit>,
    pub sites: Vec<crate::core::models::Site>,
    /// 已在途/已派发的站点数（下一个待派发站点下标）
    pub next_site: usize,
    /// 当前在途请求数（最多 4 个）
    pub pending: usize,
    pub error_count: usize,
    /// 搜索编号：每次重新搜索自增，用于丢弃旧搜索的迟到结果
    pub generation: u64,
    pub suggest: SuggestState,
}

/// 搜索联想状态（对齐原 `SearchBar.kt`：500ms 防抖 + 丢弃过期响应）
#[derive(Default)]
pub struct SuggestState {
    /// 当前展示的联想词
    pub items: Vec<String>,
    /// items 对应的关键词
    pub for_query: String,
    /// 正在请求中的关键词（避免同一词重复发请求）
    pub pending_for: String,
    /// 最近一次输入变化时间，用于 500ms 防抖
    pub dirty_at: Option<Instant>,
    /// 搜索已执行/已按 Esc：在下次输入前不再弹出
    pub suppressed: bool,
}

impl SuggestState {
    pub fn on_input(&mut self) {
        self.dirty_at = Some(Instant::now());
        self.suppressed = false;
    }

    pub fn close(&mut self) {
        self.items.clear();
        self.for_query.clear();
        self.pending_for.clear();
        self.dirty_at = None;
    }

    /// 收起且暂停弹出，直到用户再次输入（对齐原 `searchFun` 里清空 suggestions 的行为）
    pub fn suppress(&mut self) {
        self.close();
        self.suppressed = true;
    }

    /// 只接受与在途请求关键词一致的响应，否则丢弃
    pub fn absorb(&mut self, query: String, items: Vec<String>) {
        if query == self.pending_for {
            self.items = items;
            self.for_query = query;
            self.pending_for.clear();
        }
    }
}

impl SearchState {
    pub fn reset(&mut self, query: String) {
        self.generation = self.generation.wrapping_add(1);
        self.query = query;
        self.results.clear();
        self.sites.clear();
        self.next_site = 0;
        self.pending = 0;
        self.error_count = 0;
        self.suggest.suppress();
    }
}

impl TVApp {
    pub fn ui_search(&mut self, ctx: &egui::Context) {
        let mut input_rect: Option<egui::Rect> = None;
        egui::TopBottomPanel::top("search_bar")
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::symmetric(20, 12)),
            )
            .show(ctx, |ui| {
                let mut changed = false;
                let mut enter = false;
                ui.horizontal(|ui| {
                    let btn_w = 88.0;
                    // 预留输入框外框左右内边距（14*2）与间距
                    let input_w = (ui.available_width() - btn_w - 12.0 - 30.0).max(200.0);
                    let frame_resp = egui::Frame::new()
                        .fill(INPUT_BG)
                        .stroke(Stroke::new(1.0, BORDER))
                        .corner_radius(11)
                        .inner_margin(egui::Margin::symmetric(14, 7))
                        .show(ui, |ui| {
                            ui.set_width(input_w);
                            ui.horizontal(|ui| {
                                // 矢量放大镜图标
                                let (icon_rect, _) =
                                    ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::hover());
                                let p = ui.painter_at(icon_rect);
                                let c = icon_rect.center();
                                let st = Stroke::new(1.4_f32, TEXT_FAINT);
                                p.circle_stroke(Pos2::new(c.x - 1.0, c.y - 1.0), 4.0, st);
                                p.line_segment(
                                    [
                                        Pos2::new(c.x + 2.0, c.y + 2.0),
                                        Pos2::new(c.x + 6.0, c.y + 6.0),
                                    ],
                                    st,
                                );
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.search.input)
                                        .frame(false)
                                        .hint_text(RichText::new("搜索影视剧、综艺、动漫…").color(TEXT_FAINT))
                                        .desired_width(f32::INFINITY),
                                );
                                changed = resp.changed();
                                enter = resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            });
                        });
                    input_rect = Some(frame_resp.response.rect);
                    if theme::button_min_width(ui, "搜索", theme::ButtonKind::Primary, btn_w).clicked()
                        || enter
                    {
                        self.search.suggest.suppress();
                        self.do_search();
                        changed = false;
                    }
                });
                if changed {
                    self.search.suggest.on_input();
                }
                if !self.search.query.is_empty() {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("「{}」", self.search.query))
                                .color(TEXT)
                                .size(13.0)
                                .strong(),
                        );
                        ui.label(RichText::new("·").color(TEXT_FAINT));
                        ui.label(
                            RichText::new(format!("{} 条结果", self.search.results.len()))
                                .color(TEXT_DIM)
                                .size(12.5),
                        );
                        ui.label(RichText::new("·").color(TEXT_FAINT));
                        ui.label(
                            RichText::new(format!(
                                "{} / {} 站点完成",
                                self.search.next_site - self.search.pending,
                                self.search.sites.len()
                            ))
                            .color(TEXT_DIM)
                            .size(12.5),
                        );
                    });
                }
            });

        // 联想下拉层（画在面板之后，避免被面板裁切）
        if let Some(rect) = input_rect {
            self.pump_suggest(ctx, rect);
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::symmetric(20, 10)),
            )
            .show(ctx, |ui| {
                theme::paint_backdrop(ui);
                let hits = self.search.results.clone();
                if hits.is_empty() && self.search.query.is_empty() {
                    // 搜索页空态即热搜面板（对齐原项目 SearchPage 的 HotPanel）
                    if let Some(title) = hot_panel(ui, &self.hot.items) {
                        self.search.input = title;
                        self.do_search();
                    }
                    return;
                }
                ScrollArea::vertical()
                    .id_salt("search_results_scroll")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                    if hits.is_empty() {
                        ui.add_space(90.0);
                        ui.vertical_centered(|ui| {
                            if self.search.pending > 0 {
                                ui.add(egui::Spinner::new().size(28.0));
                                ui.add_space(10.0);
                                ui.label(RichText::new("正在搜索各站点…").color(TEXT_DIM).size(15.0));
                            } else {
                                ui.label(RichText::new("✦").color(TEXT_FAINT).size(34.0));
                                ui.add_space(8.0);
                                ui.label(RichText::new("未找到相关内容").color(TEXT_DIM).size(15.0));
                                ui.add_space(4.0);
                                ui.label(RichText::new("换个关键词试试").color(TEXT_FAINT).size(12.5));
                            }
                        });
                    } else {
                        let cell_w = 154.0;
                        let gap = 14.0;
                        let cols = ((ui.available_width() / (cell_w + gap)).floor() as usize).max(1);
                        let chunks: Vec<&[SearchHit]> = hits.chunks(cols).collect();
                        egui::Grid::new("search_grid").spacing([gap as f32, 20.0]).show(ui, |ui| {
                            for chunk in chunks {
                                for hit in chunk {
                                    ui.vertical(|ui| {
                                        let resp = self.poster_cell(ui, &hit.vod.vod_pic, &hit.vod.vod_name, &hit.vod.vod_remarks, cell_w, &hit.site_key);
                                        if resp.clicked() {
                                            let (sk, vid) = (hit.site_key.clone(), hit.vod.vod_id.clone());
                                            self.open_detail(sk, vid);
                                        }
                                        ui.label(RichText::new(trunc(&hit.site_name, 10)).color(TEXT_FAINT).size(11.5));
                                    });
                                }
                                ui.end_row();
                            }
                        });
                    }

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if self.search.pending > 0 {
                            ui.add(egui::Spinner::new().size(15.0));
                            ui.label(RichText::new("搜索中…").color(TEXT_DIM).size(12.5));
                        } else if self.search.next_site >= self.search.sites.len() {
                            ui.label(RichText::new("已搜索全部站点").color(TEXT_FAINT).size(12.5));
                        }
                    });
                    ui.add_space(12.0);
                });
            });
    }
}

/// 热搜面板：对齐原项目 `HotPanel` / `HotItem`
/// title 卡片主文字为热搜标题，副文字为 `upinfo`；悬停显示 `comment` + `description`；点击返回词条用于直接搜索
fn hot_panel(ui: &mut egui::Ui, items: &[HotData]) -> Option<String> {
    let mut picked: Option<String> = None;

    theme::section_header(ui, "热搜", None);
    ui.add_space(2.0);
    if !items.is_empty() {
        ui.label(
            RichText::new(format!("{} 条热门内容 · 点击直接搜索", items.len()))
                .color(TEXT_DIM)
                .size(12.5),
        );
    }
    ui.add_space(10.0);

    if items.is_empty() {
        ui.label(RichText::new("热搜暂不可用：需要联网拉取，后台刷新完成后会自动出现").color(TEXT_DIM));
        return None;
    }

    ScrollArea::vertical()
        .id_salt("hot_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, h) in items.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(252.0, 70.0), Sense::click());
                    let hovered = resp.hovered();
                    let painter = ui.painter_at(rect);

                    painter.rect(
                        rect,
                        12.0,
                        if hovered { CARD_HOVER } else { CARD },
                        Stroke::new(
                            1.0,
                            if hovered {
                                Color32::from_rgba_unmultiplied(98, 182, 255, 120)
                            } else {
                                BORDER_SOFT
                            },
                        ),
                        StrokeKind::Inside,
                    );

                    // 排名徽标：前 3 名用金色
                    let rank_rect = egui::Rect::from_min_size(
                        Pos2::new(rect.left() + 12.0, rect.top() + 12.0),
                        Vec2::new(26.0, 22.0),
                    );
                    let rank_color = if i < 3 { GOLD } else { TEXT_FAINT };
                    painter.rect_filled(rank_rect, 6.0, Color32::from_rgba_unmultiplied(98, 182, 255, 22));
                    painter.text(
                        rank_rect.center(),
                        Align2::CENTER_CENTER,
                        format!("{}", i + 1),
                        FontId::proportional(12.0),
                        rank_color,
                    );

                    painter.text(
                        Pos2::new(rect.left() + 48.0, rect.top() + 11.0),
                        Align2::LEFT_TOP,
                        trunc(h.title.trim(), 11),
                        FontId::proportional(14.5),
                        if hovered { ACCENT } else { TEXT },
                    );
                    let sub = if h.upinfo.trim().is_empty() {
                        "—".to_string()
                    } else {
                        trunc(h.upinfo.trim(), 13)
                    };
                    painter.text(
                        Pos2::new(rect.left() + 48.0, rect.top() + 37.0),
                        Align2::LEFT_TOP,
                        sub,
                        FontId::proportional(11.5),
                        TEXT_FAINT,
                    );

                    let has_tip = !h.comment.trim().is_empty() || !h.description.trim().is_empty();
                    let resp = if has_tip {
                        resp.on_hover_ui(|ui| {
                            ui.set_max_width(300.0);
                            if !h.comment.trim().is_empty() {
                                ui.label(RichText::new(h.comment.trim()).color(TEXT).strong());
                            }
                            if !h.description.trim().is_empty() {
                                ui.add_space(4.0);
                                ui.label(RichText::new(h.description.trim()).color(TEXT_DIM).size(12.0));
                            }
                        })
                    } else {
                        resp
                    };
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        picked = Some(h.title.clone());
                    }
                }
            });
        });

    picked
}

impl TVApp {
    /// 搜索联想：输入停顿 500ms 后请求 iqiyi suggest，结果用浮层列出（对齐原 `SearchBar.kt`）
    fn pump_suggest(&mut self, ctx: &egui::Context, anchor: egui::Rect) {
        let q = self.search.input.trim().to_string();
        if q.is_empty() {
            self.search.suggest.close();
            return;
        }
        // 搜索已执行或已按 Esc：等用户再次输入才恢复
        if self.search.suggest.suppressed {
            return;
        }

        // 防抖：输入变化后固定等待 500ms，期间不请求
        if let Some(t) = self.search.suggest.dirty_at {
            let due = t + Duration::from_millis(500);
            let now = Instant::now();
            if now < due {
                ctx.request_repaint_after(due - now);
                return;
            }
            self.search.suggest.dirty_at = None;
        }

        if q != self.search.suggest.for_query && q != self.search.suggest.pending_for {
            self.search.suggest.pending_for = q.clone();
            let tx = self.event_tx.clone();
            let key = q.clone();
            std::thread::spawn(move || match crate::core::suggest::fetch(&key) {
                Ok(items) => {
                    let _ = tx.send(AppEvent::Suggest { query: key, items });
                }
                Err(e) => {
                    crate::core::log::warn(format!("联想请求失败: {e:#}"));
                    let _ = tx.send(AppEvent::Suggest {
                        query: key,
                        items: Vec::new(),
                    });
                }
            });
        }

        // Esc 收起（下次输入仍可再次弹出）
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.search.suggest.suppress();
            return;
        }

        if self.search.suggest.for_query != q || self.search.suggest.items.is_empty() {
            return;
        }

        let items = self.search.suggest.items.clone();
        let mut picked: Option<String> = None;
        egui::Area::new(egui::Id::new("search_suggest"))
            .order(egui::Order::Foreground)
            .fixed_pos(anchor.left_bottom() + egui::vec2(0.0, 6.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(12)
                    .inner_margin(egui::Margin::symmetric(8, 8))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 20,
                        spread: 0,
                        color: Color32::from_black_alpha(100),
                    })
                    .show(ui, |ui| {
                        ui.set_width(anchor.width() - 16.0);
                        ScrollArea::vertical()
                            .id_salt("suggest_scroll")
                            .max_height(260.0)
                            .show(ui, |ui| {
                            for it in &items {
                                let resp = ui.add_sized(
                                    [ui.available_width(), 30.0],
                                    egui::Button::new(RichText::new(it).color(TEXT)).frame(false),
                                );
                                if resp.clicked() {
                                    picked = Some(it.clone());
                                }
                            }
                        });
                    });
            });

        if let Some(v) = picked {
            self.search.input = v;
            self.search.suggest.suppress();
            self.do_search();
        }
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
