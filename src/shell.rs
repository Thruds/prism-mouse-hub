use super::*;

pub fn header(ui: &mut Ui, title: &str, connection: &str, busy: bool, error: &str) -> bool {
    let mut refresh = false;
    ui.horizontal(|ui| {
        ui.label(text(title, 29., INK).strong());
        ui.add_space(4.);
        let (color, status) = if busy {
            (BLUE, "通信中…")
        } else if !error.is_empty() {
            (Color32::from_rgb(181, 77, 30), "要確認")
        } else {
            (Color32::from_rgb(16, 141, 116), connection)
        };
        let (r, _) = ui.allocate_exact_size(vec2(9., 9.), Sense::hover());
        ui.painter().circle_filled(r.center(), 4., color);
        ui.label(text(status, 14., MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            refresh = ui
                .add_enabled(!busy, pill("再読み込み", true))
                .on_hover_text("F5 で現在の設定を読み直します")
                .clicked();
        });
    });
    if !busy && !error.is_empty() {
        ui.add(Label::new(text(error, 14., Color32::from_rgb(152, 55, 31))).wrap());
    }
    ui.add_space(5.);
    refresh
        || (!busy
            && !ui.ctx().wants_keyboard_input()
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F5)))
}

fn prism(p: &Painter, center: Pos2) {
    let tip = center + vec2(0., -14.);
    let mid = center + vec2(0., 4.);
    let l = center + vec2(-15., 11.);
    let r = center + vec2(15., 11.);
    for (v, c) in [
        ([l, tip, mid], Color32::from_rgb(48, 155, 244)),
        ([r, tip, mid], Color32::from_rgb(103, 92, 224)),
        ([l, mid, r], Color32::from_rgb(29, 192, 182)),
    ] {
        p.add(Shape::convex_polygon(v.to_vec(), c, Stroke::NONE));
    }
}

fn device_icon(p: &Painter, c: Pos2, page: Page, color: Color32) {
    let s = Stroke::new(1.65, color);
    let outline = |center, size, radius| {
        p.rect_stroke(
            Rect::from_center_size(center, size),
            radius,
            s,
            StrokeKind::Middle,
        );
    };
    match page {
        Page::Mouse => {
            outline(c, vec2(14., 21.), 7.);
            p.line_segment([c - vec2(0., 6.), c - vec2(0., 2.)], Stroke::new(2., color));
        }
        Page::Audio => {
            let arc = (0..=16)
                .map(|i| c + Vec2::angled(std::f32::consts::PI * (1. + i as f32 / 16.)) * 9.)
                .collect();
            p.add(Shape::line(arc, s));
            for x in [-7., 7.] {
                outline(c + vec2(x, 4.), vec2(4., 9.), 2.);
            }
        }
        Page::Keyboard => {
            outline(c, vec2(23., 16.), 3.);
            for y in [-4., 0.] {
                for x in -2..=2 {
                    p.circle_filled(c + vec2(x as f32 * 4., y), 0.9, color);
                }
            }
            p.line_segment([c + vec2(-5., 4.), c + vec2(5., 4.)], s);
        }
    }
}

fn nav_row(ui: &mut Ui, page: Page, active: bool, title: &str, desc: &str) -> Response {
    let (rect, res) = ui.allocate_exact_size(vec2(ui.available_width(), 57.), Sense::click());
    res.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), active, title)
    });
    let p = ui.painter();
    let t = if ui.style().animation_time > 0. {
        ui.ctx().animate_bool(res.id.with("selected"), active)
    } else {
        u8::from(active) as f32
    };
    if t > 0. || res.hovered() {
        let bg = Color32::from_rgba_unmultiplied(
            218,
            235,
            255,
            if res.hovered() { 220 } else { (237. * t) as u8 },
        );
        p.rect_filled(rect, 12., bg);
    }
    if active {
        p.rect_filled(
            Rect::from_center_size(rect.left_center() + vec2(2., 0.), vec2(3., 22.)),
            2.,
            BLUE,
        );
    }
    if res.has_focus() {
        p.rect_stroke(rect, 12., Stroke::new(1., BLUE), StrokeKind::Inside);
    }
    let center = rect.left_center();
    let color = if active { BLUE } else { INK };
    device_icon(p, center + vec2(23., 0.), page, color);
    p.text(
        center + vec2(44., -10.),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(16.),
        color,
    );
    p.text(
        center + vec2(44., 11.),
        Align2::LEFT_CENTER,
        desc,
        FontId::proportional(12.),
        MUTED,
    );
    res.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn reading(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(text(label, 13., MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(text(value, 14., INK).strong());
        });
    });
}

pub fn battery(ui: &mut Ui, value: u8) {
    reading(ui, "バッテリー", &format!("{value}%"));
    ui.add(
        ProgressBar::new(value as f32 / 100.)
            .desired_height(5.)
            .fill(if value <= 15 {
                Color32::from_rgb(213, 91, 64)
            } else {
                BLUE
            }),
    );
}

impl App {
    pub fn sidebar(&mut self, ui: &mut Ui, ctx: &Context, rect: Rect) {
        let compact = rect.width() < 185.;
        Frame::new()
            .fill(Color32::from_white_alpha(196))
            .corner_radius(20)
            .stroke(Stroke::new(1., Color32::WHITE))
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(rect.size() - Vec2::splat(26.));
                ui.horizontal(|ui| {
                    ui.set_min_height(45.);
                    let (r, logo) = ui.allocate_exact_size(vec2(33., 32.), Sense::hover());
                    prism(ui.painter(), r.center());
                    logo.on_hover_text(concat!(
                        "Radix Icons & Radix Themes\n",
                        include_str!("../assets/Radix-LICENSE.txt"),
                        "\n",
                        include_str!("../assets/Radix-Themes-LICENSE.txt")
                    ));
                    ui.label(text("Prism Hub", if compact { 18. } else { 22. }, INK).strong());
                });
                ui.add_space(12.);
                ui.label(text("デバイス", 13., MUTED));
                let switching = !self.devices.busy() && !self.bindings.busy();
                for (page, title, desc, key) in [
                    (Page::Mouse, "PRO X 2", "マウス", Key::Num1),
                    (Page::Audio, "A50 X", "ヘッドセット", Key::Num2),
                    (Page::Keyboard, "K70 MAX", "キーボード", Key::Num3),
                ] {
                    let selected = self.devices.page == page;
                    let clicked = ui
                        .add_enabled_ui(switching, |ui| nav_row(ui, page, selected, title, desc))
                        .inner
                        .clicked();
                    let shortcut = switching
                        && !ctx.wants_keyboard_input()
                        && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, key));
                    if (clicked || shortcut) && !selected {
                        self.devices.select(page, ctx);
                        if page == Page::Mouse {
                            self.check_connection(ctx);
                            if self.live.is_none() && self.pending.is_none() {
                                self.run(ctx, None);
                            }
                        }
                    }
                }
                ui.add_space(9.);
                ui.separator();
                if rect.height() >= 485. {
                    ui.add_space(6.);
                    ui.label(text("読み取り値", 13., MUTED));
                    if self.devices.page == Page::Mouse {
                        if let Some(s) = self.live.as_ref() {
                            if let Some(b) = s.battery {
                                battery(ui, b);
                            }
                            if s.sensor.x == s.sensor.y {
                                reading(ui, "感度", &format!("{} DPI", s.sensor.x));
                            } else {
                                reading(ui, "X / Y", &format!("{} / {}", s.sensor.x, s.sensor.y));
                            }
                            reading(ui, "レート", &format!("{} Hz", 125u32 << s.rate));
                        } else {
                            ui.label("—");
                        }
                    } else {
                        self.devices.summary(ui);
                    }
                }
                if ui.available_height() > 47. {
                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        ui.label(text("F5　再読み込み", 12., MUTED));
                        ui.label(text("Ctrl + 1〜3　機器切替", 12., MUTED));
                    });
                }
            });
    }
}
