//! `ColorChooserDialogViewModel`: the four CMYK percentages of a color (0 to 100), edited by the dialog; `Color` assembles
//! and decomposes them (`PurplePenViewModels/ColorChooserDialogViewModel.cs`, written for batch 5.5c).

use pp_core::color::CmykColor;

/// The CMYK color chooser (`ColorChooserDialogViewModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ColorChooserDialogViewModel {
    /// `Cyan`, percent.
    pub cyan: f64,
    /// `Magenta`, percent.
    pub magenta: f64,
    /// `Yellow`, percent.
    pub yellow: f64,
    /// `Black`, percent.
    pub black: f64,
}

impl ColorChooserDialogViewModel {
    /// `Color` (get): `CmykColor.FromCmyk(Cyan / 100, ...)`.
    pub fn color(&self) -> CmykColor {
        CmykColor::from_cmyk(
            (self.cyan / 100.0) as f32,
            (self.magenta / 100.0) as f32,
            (self.yellow / 100.0) as f32,
            (self.black / 100.0) as f32,
        )
    }

    /// `Color` (set): the percentages are the components times 100.
    pub fn set_color(&mut self, value: CmykColor) {
        self.cyan = f64::from(value.cyan) * 100.0;
        self.magenta = f64::from(value.magenta) * 100.0;
        self.yellow = f64::from(value.yellow) * 100.0;
        self.black = f64::from(value.black) * 100.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_round_trips_through_the_percentages() {
        let mut vm = ColorChooserDialogViewModel::default();
        vm.set_color(CmykColor::from_cmyk(0.25, 0.5, 0.75, 1.0));
        assert!((vm.cyan - 25.0).abs() < 1e-4 && (vm.magenta - 50.0).abs() < 1e-4);
        assert!((vm.yellow - 75.0).abs() < 1e-4 && (vm.black - 100.0).abs() < 1e-4);
        assert_eq!(CmykColor::from_cmyk(0.25, 0.5, 0.75, 1.0), vm.color());
        vm.cyan = 10.0;
        assert_eq!(CmykColor::from_cmyk(0.1, 0.5, 0.75, 1.0), vm.color());
    }
}
