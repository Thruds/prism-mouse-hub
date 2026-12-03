use eframe::egui::*;

// Rows in the 2x atlas produced by design/render_controls.py.
#[derive(Clone, Copy)]
pub enum Material {
    White,
    Ice,
    Coral,
    Rail,
    Range,
    Thumb,
    On,
    Off,
}
impl Material {
    fn size(self) -> Vec2 {
        match self {
            Self::Rail | Self::Range => vec2(40., 8.),
            Self::Thumb => Vec2::splat(22.),
            Self::On | Self::Off => vec2(42., 24.),
            _ => vec2(40., 36.),
        }
    }
}
pub fn install(ctx: &Context) {
    let pixels = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(
        include_bytes!("../assets/radix-controls.zlib"),
        128 * 1024 * 4,
    )
    .expect("invalid control atlas");
    let image = ColorImage::from_rgba_unmultiplied([128, 1024], &pixels);
    let handle = ctx.load_texture("Radix Themes classic", image, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(Id::new("control-atlas"), handle));
}
// Keep the corner radii, borders and shadow falloff at their authored size.
pub fn paint(ui: &Ui, material: Material, rect: Rect, tint: Color32) {
    let texture = ui
        .ctx()
        .data(|d| d.get_temp::<TextureHandle>(Id::new("control-atlas")))
        .unwrap();
    let size = material.size();
    let row = material as usize;
    let axis = |start: f32, end: f32, span: f32, offset: f32, total: f32| {
        let edge = (span * 0.5 - 1.).min(11.);
        let cap = edge.min((end - start) * 0.5);
        let src = offset + (64. - span) * 0.5;
        (
            [start - 6., start + cap, end - cap, end + 6.],
            [
                (src - 6.) / total,
                (src + edge) / total,
                (src + span - edge) / total,
                (src + span + 6.) / total,
            ],
        )
    };
    let (xs, us) = axis(rect.left(), rect.right(), size.x, 0., 64.);
    let (ys, vs) = axis(rect.top(), rect.bottom(), size.y, 64. * row as f32, 512.);
    let mut mesh = Mesh::with_texture(texture.id());
    mesh.reserve_triangles(18);
    mesh.reserve_vertices(36);
    for y in 0..3 {
        for x in 0..3 {
            mesh.add_rect_with_uv(
                Rect::from_min_max(pos2(xs[x], ys[y]), pos2(xs[x + 1], ys[y + 1])),
                Rect::from_min_max(pos2(us[x], vs[y]), pos2(us[x + 1], vs[y + 1])),
                tint,
            );
        }
    }
    ui.painter().add(mesh);
}

pub fn centered(ui: &Ui, rect: Rect, label: &str, size: f32, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(size), color);
    let origin = rect.center() - galley.mesh_bounds.center().to_vec2();
    ui.painter().galley(origin, galley, color);
}

pub struct Control<'a> {
    label: &'a str,
    material: Option<Material>,
    size: Vec2,
}
impl<'a> Control<'a> {
    pub fn new(label: &'a str, material: Option<Material>) -> Self {
        Self {
            label,
            material,
            size: vec2(48., 32.),
        }
    }
    pub fn min_size(mut self, size: Vec2) -> Self {
        self.size = size;
        self
    }
}
impl Widget for Control<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let font = FontId::proportional(14.);
        let galley = ui
            .painter()
            .layout_no_wrap(self.label.to_owned(), font, Color32::PLACEHOLDER);
        let size = self.size.max(galley.size() + vec2(18., 6.));
        let (r, res) = ui.allocate_exact_size(size, Sense::click());
        res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, res.enabled(), self.label));
        let res = res.on_hover_cursor(CursorIcon::PointingHand);
        let tint = if res.is_pointer_button_down_on() {
            Color32::from_gray(225)
        } else {
            Color32::WHITE
        };
        if let Some(mat) = self.material {
            if res.enabled() {
                paint(ui, mat, r, tint);
            } else {
                ui.painter()
                    .rect_filled(r, 9., Color32::from_rgb(218, 230, 245));
            }
        } else if res.hovered() && res.enabled() {
            ui.painter()
                .rect_filled(r, 8., Color32::from_white_alpha(168));
        }
        if res.has_focus() {
            ui.painter().rect_stroke(
                r.expand(1.),
                10.,
                Stroke::new(1., super::BLUE),
                StrokeKind::Outside,
            );
        }
        let color = if !res.enabled() {
            super::MUTED
        } else if matches!(self.material, Some(Material::Coral)) {
            Color32::WHITE
        } else if matches!(self.material, Some(Material::White)) {
            super::BLUE
        } else {
            super::INK
        };
        if matches!(self.label, "−" | "+") {
            let c = r.center();
            let stroke = Stroke::new(1.7, color);
            ui.painter()
                .line_segment([c - vec2(5., 0.), c + vec2(5., 0.)], stroke);
            if self.label == "+" {
                ui.painter()
                    .line_segment([c - vec2(0., 5.), c + vec2(0., 5.)], stroke);
            }
        } else {
            ui.painter().galley(
                r.center() - galley.mesh_bounds.center().to_vec2(),
                galley,
                color,
            );
        }
        res
    }
}

pub fn slider(ui: &mut Ui, index: &mut usize, last: usize) {
    let res = ui
        .scope(|ui| {
            ui.set_opacity(0.);
            ui.spacing_mut().slider_width = ui.available_width();
            ui.add(Slider::new(index, 0..=last).show_value(false))
        })
        .inner;
    let r = res.rect;
    let rail = Rect::from_center_size(r.center(), vec2(r.width(), 8.));
    paint(ui, Material::Rail, rail, Color32::WHITE);
    let travel = r.x_range().shrink(r.height() / 2.5);
    let x = lerp(travel, *index as f32 / last.max(1) as f32);
    let fill = Rect::from_min_max(rail.min, pos2(x, rail.bottom()));
    paint(ui, Material::Range, fill, Color32::WHITE);
    let thumb = Rect::from_center_size(pos2(x, r.center().y), Vec2::splat(22.));
    paint(ui, Material::Thumb, thumb, Color32::WHITE);
    if res.has_focus() {
        ui.painter()
            .circle_stroke(thumb.center(), 12., Stroke::new(1., super::BLUE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skinned_controls_accept_pointer_input_at_both_slider_ends() {
        let ctx = Context::default();
        install(&ctx);
        let mut value = 50;
        let mut clicked = false;
        let mut frame = |events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(340., 160.))),
                events,
                ..Default::default()
            };
            let mut panel = Rect::NOTHING;
            let mut button = Rect::NOTHING;
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let r = ui.add(Control::new("Apply", Some(Material::Coral)));
                    clicked |= r.clicked();
                    button = r.rect;
                    panel = ui.scope(|ui| slider(ui, &mut value, 100)).response.rect;
                });
            });
            (button, panel, value)
        };
        let (button, track, _) = frame(vec![]);
        let press = |pos, pressed| {
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]
        };
        frame(press(button.center(), true));
        frame(press(button.center(), false));
        for (x, want) in [(track.left() + 1., 0), (track.right() - 1., 100)] {
            let p = pos2(x, track.center().y);
            frame(press(p, true));
            assert_eq!(frame(press(p, false)).2, want);
        }
        assert!(clicked);
    }
}
