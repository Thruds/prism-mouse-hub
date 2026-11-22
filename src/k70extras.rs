//! K70 MAX per-key RGB and host macro system.
//!
//! Exposes [`K70Extras`] with a [`show`][K70Extras::show] method that renders
//! a default panel inside any egui [`Ui`][eframe::egui::Ui].
//!
//! Submodules:
//! - [`rgb`]    – per-key colour control over the vendor HID interface
//! - [`macros`] – host-side macros via device-scoped Windows RawInput

pub mod macros;
pub mod rgb;

use eframe::egui;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Rgb,
    Macros,
}

/// Per-key RGB and host-macro panel for the Corsair K70 MAX (PID 0x1BC0).
///
/// Construct with [`K70Extras::default()`] and call [`show`][Self::show] once
/// per egui frame inside the K70 section of your UI.
pub struct K70Extras {
    pub rgb: rgb::RgbPanel,
    pub macros: macros::MacroPanel,
    tab: Tab,
}

impl Default for K70Extras {
    fn default() -> Self {
        Self {
            rgb: rgb::RgbPanel::new(),
            macros: macros::MacroPanel::new(),
            tab: Tab::Rgb,
        }
    }
}

impl K70Extras {
    pub fn select_macros(&mut self, active: bool) {
        self.tab = if active { Tab::Macros } else { Tab::Rgb };
    }
    /// Render the default panel.  Call once per frame inside any egui `Ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (t, label) in [(Tab::Rgb, "キー別RGB"), (Tab::Macros, "マクロ")] {
                if ui.add(crate::pill(label, self.tab == t)).clicked() {
                    self.tab = t;
                }
            }
        });
        ui.separator();
        match self.tab {
            Tab::Rgb => self.rgb.show(ui),
            Tab::Macros => self.macros.show(ui),
        }
    }
}
