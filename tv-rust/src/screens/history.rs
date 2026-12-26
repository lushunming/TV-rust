//! 历史记录页

use crate::app::TVApp;
use crate::theme::{self, BORDER_SOFT, CARD, CARD_HOVER, DANGER, TEXT, TEXT_DIM, TEXT_FAINT};
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Vec2};

impl TVApp {
    pub fn ui_history(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("history_top")
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::symmetric(20, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("观看历史").color(TEXT).size(21.0).strong());
                    let count = self.history_store.list().len();
                    if count > 0 {
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("{} 条记录", count)).color(TEXT_FAINT).size(12.5));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if count > 0
                            && theme::button(ui, "清空全部", theme::ButtonKind::Danger).clicked()
                        {
                            self.history_store.clear();
                            self.toast("历史已清空");
                        }
                    });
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
                let entries = self.history_store.list();
                if entries.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("✦").color(TEXT_FAINT).size(36.0));
                            ui.add_space(8.0);
                            ui.label(RichText::new("暂无观看记录").color(TEXT_DIM).size(15.0));
                            ui.add_space(4.0);
                            ui.label(RichText::new("去首页挑一部开始观看吧").color(TEXT_FAINT).size(12.5));
                        });
                    });
                    return;
                }

                let mut open: Option<(String, String)> = None;
                let mut remove: Option<String> = None;

                ScrollArea::vertical()
                    .id_salt("history_scroll")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                    ui.add_space(2.0);
                    for (idx, e) in entries.iter().enumerate() {
                        let width = ui.available_width();
                        let (row_rect, _) =
                            ui.allocate_exact_size(Vec2::new(width, 60.0), Sense::hover());
                        let delete_rect = Rect::from_min_size(
                            Pos2::new(row_rect.right() - 74.0, row_rect.center().y - 15.0),
                            Vec2::new(62.0, 30.0),
                        );
                        let main_rect = Rect::from_min_max(
                            row_rect.min,
                            Pos2::new(delete_rect.left() - 10.0, row_rect.max.y),
                        );
                        let base_id = egui::Id::new(("history_row", idx, &e.key));
                        let main_resp = ui.interact(main_rect, base_id, Sense::click());
                        let del_resp = ui.interact(delete_rect, base_id.with("del"), Sense::click());
                        let hovered = main_resp.hovered();
                        let del_hovered = del_resp.hovered();
                        let painter = ui.painter_at(row_rect);

                        painter.rect(
                            row_rect,
                            12.0,
                            if hovered { CARD_HOVER } else { CARD },
                            Stroke::new(
                                1.0,
                                if hovered {
                                    Color32::from_rgba_unmultiplied(98, 182, 255, 110)
                                } else {
                                    BORDER_SOFT
                                },
                            ),
                            StrokeKind::Inside,
                        );

                        // 标题
                        painter.text(
                            Pos2::new(row_rect.left() + 16.0, row_rect.top() + 11.0),
                            Align2::LEFT_TOP,
                            trunc(&e.vod_name, 38),
                            FontId::proportional(14.5),
                            if hovered { theme::ACCENT } else { TEXT },
                        );
                        // 集名
                        let sub = if e.ep_name.trim().is_empty() {
                            "—".to_string()
                        } else {
                            trunc(&e.ep_name, 48)
                        };
                        painter.text(
                            Pos2::new(row_rect.left() + 16.0, row_rect.top() + 35.0),
                            Align2::LEFT_TOP,
                            sub,
                            FontId::proportional(12.0),
                            TEXT_DIM,
                        );
                        // 时间
                        painter.text(
                            Pos2::new(delete_rect.left() - 18.0, row_rect.center().y),
                            Align2::RIGHT_CENTER,
                            trunc_time(e.create_time),
                            FontId::proportional(12.0),
                            TEXT_FAINT,
                        );
                        // 删除按钮
                        painter.rect(
                            delete_rect,
                            8.0,
                            if del_hovered {
                                Color32::from_rgba_unmultiplied(242, 122, 134, 34)
                            } else {
                                Color32::TRANSPARENT
                            },
                            Stroke::new(
                                1.0,
                                Color32::from_rgba_unmultiplied(
                                    242,
                                    122,
                                    134,
                                    if del_hovered { 130 } else { 55 },
                                ),
                            ),
                            StrokeKind::Inside,
                        );
                        painter.text(
                            delete_rect.center(),
                            Align2::CENTER_CENTER,
                            "删除",
                            FontId::proportional(12.5),
                            if del_hovered { DANGER } else { TEXT_DIM },
                        );

                        if main_resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            open = Some((e.site_key.clone(), e.vod_id.clone()));
                        }
                        if del_resp.clicked() {
                            remove = Some(e.key.clone());
                        }
                        ui.add_space(8.0);
                    }
                    ui.add_space(6.0);
                });

                if let Some(k) = remove {
                    self.history_store.remove(&k);
                }
                if let Some((sk, vid)) = open {
                    self.open_detail(sk, vid);
                }
            });
    }
}

fn trunc_time(ms: i64) -> String {
    use std::time::{Duration, UNIX_EPOCH};
    let d = UNIX_EPOCH + Duration::from_millis(ms.max(0) as u64);
    let now = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let _ = (d, now);
    if let Ok(elapsed) = (UNIX_EPOCH + Duration::from_millis(ms.max(0) as u64)).elapsed() {
        let mins = elapsed.as_secs() / 60;
        if mins < 1 {
            "刚刚".to_string()
        } else if mins < 60 {
            format!("{} 分钟前", mins)
        } else if mins < 60 * 24 {
            format!("{} 小时前", mins / 60)
        } else {
            format!("{} 天前", mins / 60 / 24)
        }
    } else {
        String::new()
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
