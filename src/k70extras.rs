//! Per-key lighting and macros, selected directly in the keyboard navigation.
pub mod macros;
pub mod rgb;

pub struct K70Extras {
    pub rgb: rgb::RgbPanel,
    pub macros: macros::MacroPanel,
}
impl Default for K70Extras {
    fn default() -> Self {
        Self {
            rgb: rgb::RgbPanel::new(),
            macros: macros::MacroPanel::new(),
        }
    }
}
