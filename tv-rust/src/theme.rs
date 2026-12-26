//! 深色高级感主题 + 中文字体加载 + 通用美化控件

use egui::{Align2, Color32, CursorIcon, FontData, FontDefinitions, FontId, Margin, Response, Sense, Stroke, StrokeKind, Style, Ui, Vec2, Visuals};

/// 错误/危险提示色
pub const DANGER: Color32 = Color32::from_rgb(242, 122, 134);

/// 深邃夜蓝背景
pub const BG: Color32 = Color32::from_rgb(10, 16, 26);
/// 顶栏 / 面板背景
pub const BG_PANEL: Color32 = Color32::from_rgb(13, 22, 36);
/// 输入框背景
pub const INPUT_BG: Color32 = Color32::from_rgb(11, 19, 31);
/// 强调色
pub const ACCENT: Color32 = Color32::from_rgb(98, 182, 255);
pub const TEXT: Color32 = Color32::from_rgb(233, 240, 249);
pub const TEXT_DIM: Color32 = Color32::from_rgb(143, 160, 182);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(96, 112, 134);
/// 卡片表面
pub const CARD: Color32 = Color32::from_rgb(18, 30, 46);
/// 卡片悬停表面
pub const CARD_HOVER: Color32 = Color32::from_rgb(25, 40, 60);
/// 常规描边
pub const BORDER: Color32 = Color32::from_rgb(35, 51, 73);
/// 柔和描边
pub const BORDER_SOFT: Color32 = Color32::from_rgb(28, 42, 62);
/// 金色徽标（评分 / 备注）
pub const GOLD: Color32 = Color32::from_rgb(242, 200, 121);
/// 成功 / 在线状态
pub const GREEN: Color32 = Color32::from_rgb(90, 214, 163);

fn font_candidates() -> Vec<&'static str> {
    #[cfg(target_os = "windows")]
    {
        vec![
            "C:/Windows/Fonts/msyh.ttc",
            "C:/Windows/Fonts/msyhl.ttc",
            "C:/Windows/Fonts/simhei.ttf",
            "C:/Windows/Fonts/simsun.ttc",
        ]
    }
    #[cfg(target_os = "macos")]
    {
        vec![
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/STHeiti Light.ttc",
        ]
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        vec![
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        ]
    }
}

fn load_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for path in font_candidates() {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert("cjk".into(), FontData::from_owned(bytes).into());
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                // 中文字体放在首位，让中英文混排风格统一
                fonts.families.entry(family).or_default().insert(0, "cjk".into());
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
}

pub fn setup(ctx: &egui::Context) {
    load_fonts(ctx);

    let mut style = Style::default();
    style.visuals = Visuals::dark();
    style.visuals.dark_mode = true;
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = BG_PANEL;
    style.visuals.extreme_bg_color = INPUT_BG;
    style.visuals.faint_bg_color = BG_PANEL;
    style.visuals.code_bg_color = INPUT_BG;
    style.visuals.window_stroke = Stroke::new(1.0, BORDER);
    style.visuals.window_corner_radius = egui::CornerRadius::same(14);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(12);
    style.visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 30,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
    style.visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: Color32::from_black_alpha(90),
    };
    style.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(98, 182, 255, 70);
    style.visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    style.visuals.hyperlink_color = ACCENT;
    style.visuals.text_cursor.stroke = Stroke::new(1.5, ACCENT);

    // 交互控件配色：深色卡片 + 悬停蓝色描边
    style.visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    style.visuals.widgets.noninteractive.weak_bg_fill = BG_PANEL;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SOFT);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
    style.visuals.widgets.inactive.bg_fill = CARD;
    style.visuals.widgets.inactive.weak_bg_fill = CARD;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    style.visuals.widgets.hovered.bg_fill = CARD_HOVER;
    style.visuals.widgets.hovered.weak_bg_fill = CARD_HOVER;
    style.visuals.widgets.hovered.bg_stroke =
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(98, 182, 255, 130));
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    style.visuals.widgets.hovered.expansion = 0.0;
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(25, 42, 64);
    style.visuals.widgets.active.weak_bg_fill = Color32::from_rgb(25, 42, 64);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    style.visuals.widgets.active.expansion = 0.0;
    style.visuals.widgets.open.bg_fill = CARD_HOVER;
    style.visuals.widgets.open.weak_bg_fill = CARD_HOVER;
    style.visuals.widgets.open.bg_stroke = Stroke::new(1.0, ACCENT);
    style.visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);

    let r = egui::CornerRadius::same(9);
    let r_small = egui::CornerRadius::same(7);
    style.visuals.widgets.noninteractive.corner_radius = r_small;
    style.visuals.widgets.inactive.corner_radius = r;
    style.visuals.widgets.hovered.corner_radius = r;
    style.visuals.widgets.active.corner_radius = r;
    style.visuals.widgets.open.corner_radius = r;

    style.spacing.item_spacing = Vec2::new(12.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 7.0);
    style.spacing.interact_size = Vec2::new(40.0, 34.0);
    style.spacing.scroll.floating = true;
    style.spacing.scroll.bar_width = 9.0;
    style.spacing.scroll.floating_width = 5.0;
    style.spacing.scroll.bar_inner_margin = 6.0;
    style.spacing.scroll.handle_min_length = 36.0;

    // 整体字号与层级
    style.text_styles = [
        (egui::TextStyle::Heading, FontId::proportional(23.0)),
        (egui::TextStyle::Body, FontId::proportional(15.0)),
        (egui::TextStyle::Button, FontId::proportional(14.0)),
        (egui::TextStyle::Small, FontId::proportional(12.5)),
        (egui::TextStyle::Monospace, FontId::monospace(13.5)),
    ]
    .into();
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
}

/// 在 CentralPanel 中绘制细腻的纵向渐变背景 + 右上角柔和光晕
pub fn paint_backdrop(ui: &Ui) {
    let rect = ui.max_rect();
    let mut mesh = egui::Mesh::default();
    let top = Color32::from_rgb(13, 22, 36);
    let bottom = Color32::from_rgb(8, 13, 22);
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(egui::Shape::mesh(mesh));

    let glow = egui::pos2(rect.right() - 120.0, rect.top() + 40.0);
    for (radius, alpha) in [(460.0, 3u8), (320.0, 4), (190.0, 5)] {
        ui.painter()
            .circle_filled(glow, radius, Color32::from_rgba_unmultiplied(98, 182, 255, alpha));
    }
}

/// 通用卡片容器
pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER_SOFT))
        .corner_radius(14)
        .inner_margin(Margin::symmetric(18, 16))
}

/// 顶部导航胶囊标签
pub fn nav_pill(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let font = FontId::proportional(14.5);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), TEXT);
    let w = (galley.size().x + 30.0).max(68.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter_at(rect);

    if selected {
        painter.rect(
            rect,
            9.0,
            Color32::from_rgba_unmultiplied(98, 182, 255, 32),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(98, 182, 255, 105)),
            StrokeKind::Inside,
        );
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(rect.center().x - 8.0, rect.bottom() - 2.0), Vec2::new(16.0, 2.0)),
            1.0,
            ACCENT,
        );
    } else if hovered {
        painter.rect(rect, 9.0, CARD, Stroke::new(1.0, BORDER_SOFT), StrokeKind::Inside);
    }
    let color = if selected {
        ACCENT
    } else if hovered {
        TEXT
    } else {
        TEXT_DIM
    };
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    if hovered {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// 圆角胶囊标签（分类 / 线路 / 筛选项）
pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let font = FontId::proportional(13.5);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), TEXT);
    let w = (galley.size().x + 26.0).max(48.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter_at(rect);

    if selected {
        painter.rect(
            rect,
            15.0,
            Color32::from_rgba_unmultiplied(98, 182, 255, 32),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(98, 182, 255, 120)),
            StrokeKind::Inside,
        );
    } else if hovered {
        painter.rect(rect, 15.0, CARD_HOVER, Stroke::new(1.0, BORDER), StrokeKind::Inside);
    } else {
        painter.rect(rect, 15.0, CARD, Stroke::new(1.0, BORDER_SOFT), StrokeKind::Inside);
    }
    let color = if selected {
        ACCENT
    } else if hovered {
        TEXT
    } else {
        TEXT_DIM
    };
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// 自定义按钮类型
#[derive(Clone, Copy)]
pub enum ButtonKind {
    Primary,
    Soft,
    Ghost,
    Danger,
}

pub fn button(ui: &mut Ui, text: &str, kind: ButtonKind) -> Response {
    button_min_width(ui, text, kind, 0.0)
}

pub fn button_min_width(ui: &mut Ui, text: &str, kind: ButtonKind, min_width: f32) -> Response {
    let font = FontId::proportional(14.0);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, TEXT);
    let w = (galley.size().x + 30.0).max(min_width).max(44.0);
    paint_button(ui, text, kind, w)
}

/// 固定宽度按钮：文本过长时自动省略，用于选集等网格对齐场景
pub fn button_fixed_width(ui: &mut Ui, text: &str, kind: ButtonKind, width: f32) -> Response {
    let font = FontId::proportional(14.0);
    let max_text_w = (width - 20.0).max(16.0);
    let mut fitted = text.to_owned();
    if ui
        .painter()
        .layout_no_wrap(fitted.clone(), font.clone(), TEXT)
        .size()
        .x
        > max_text_w
    {
        let chars: Vec<char> = text.chars().collect();
        fitted = String::new();
        for n in (0..chars.len()).rev() {
            let cand = format!("{}…", chars.iter().take(n).collect::<String>());
            if ui
                .painter()
                .layout_no_wrap(cand.clone(), font.clone(), TEXT)
                .size()
                .x
                <= max_text_w
            {
                fitted = cand;
                break;
            }
        }
        if fitted.is_empty() {
            fitted = "…".to_string();
        }
    }
    paint_button(ui, &fitted, kind, width)
}

fn paint_button(ui: &mut Ui, text: &str, kind: ButtonKind, w: f32) -> Response {
    let font = FontId::proportional(14.0);
    let w = w.max(44.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    let hovered = resp.hovered();
    let (fill, stroke, text_color) = match kind {
        ButtonKind::Primary => (
            if hovered {
                Color32::from_rgb(126, 200, 255)
            } else {
                ACCENT
            },
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(160, 215, 255, 160)),
            Color32::from_rgb(8, 16, 28),
        ),
        ButtonKind::Soft => (
            if hovered {
                Color32::from_rgba_unmultiplied(98, 182, 255, 52)
            } else {
                Color32::from_rgba_unmultiplied(98, 182, 255, 28)
            },
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(98, 182, 255, if hovered { 150 } else { 85 }),
            ),
            ACCENT,
        ),
        ButtonKind::Ghost => (
            if hovered { CARD_HOVER } else { CARD },
            Stroke::new(
                1.0,
                if hovered {
                    Color32::from_rgba_unmultiplied(98, 182, 255, 130)
                } else {
                    BORDER
                },
            ),
            if hovered { ACCENT } else { TEXT },
        ),
        ButtonKind::Danger => (
            if hovered {
                Color32::from_rgba_unmultiplied(242, 122, 134, 34)
            } else {
                Color32::TRANSPARENT
            },
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(242, 122, 134, if hovered { 130 } else { 65 }),
            ),
            DANGER,
        ),
    };
    let painter = ui.painter_at(rect);
    painter.rect(rect, 9.0, fill, stroke, StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, text_color);
    if hovered {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// 顶部状态胶囊（带圆点）
pub fn status_chip(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let font = FontId::proportional(12.0);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), TEXT_DIM);
    let w = galley.size().x + 36.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect(rect, 13.0, CARD, Stroke::new(1.0, BORDER_SOFT), StrokeKind::Inside);
    painter.circle_filled(egui::pos2(rect.left() + 13.0, rect.center().y), 3.5, color);
    painter.text(
        egui::pos2(rect.left() + 22.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        TEXT_DIM,
    );
    resp
}

/// 小节标题（左侧强调竖条 + 副标题）
pub fn section_header(ui: &mut Ui, title: &str, desc: Option<&str>) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(4.0, 19.0), Sense::hover());
        ui.painter().rect_filled(rect, 2.0, ACCENT);
        ui.add_space(2.0);
        ui.label(egui::RichText::new(title).color(TEXT).size(19.0).strong());
    });
    if let Some(d) = desc {
        ui.add_space(2.0);
        ui.label(egui::RichText::new(d).color(TEXT_DIM).size(12.5));
        ui.add_space(2.0);
    }
}
