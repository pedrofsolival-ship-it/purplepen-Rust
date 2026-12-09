//! `ImageResources.cs`: the images embedded in the program, the logo background and the OCAD toolbox icons of
//! the course symbols.
//!
//! The PNG files (resources `PurplePen.Resources.logobkgd.png` and `PurplePen.Resources.OcadToolbox.*`, the
//! latter linked from `PurplePen/Images`) are copied to `data/` and embedded with `include_bytes!`. The C# keeps
//! one lazily loaded bitmap per image, read by `Services.BitmapLoader`; here the caller passes the bitmap loader
//! of its back end, and each call decodes the image again.

use pp_graphics::graphics_target::{GraphicsBitmap, GraphicsBitmapLoader, GraphicsError, GraphicsResult};

/// An embedded image of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageResource {
    /// `LogoImage` (`logobkgd.png`).
    LogoImage,
    /// `DescLine_OcadToolbox`.
    DescLineOcadToolbox,
    /// `WhiteOut_OcadToolbox`.
    WhiteOutOcadToolbox,
    /// `Number_OcadToolbox`.
    NumberOcadToolbox,
    /// `Control_OcadToolbox`.
    ControlOcadToolbox,
    /// `ExchangeStart_OcadToolbox`.
    ExchangeStartOcadToolbox,
    /// `Start_OcadToolbox`.
    StartOcadToolbox,
    /// `MapIssue_OcadToolbox`.
    MapIssueOcadToolbox,
    /// `Finish_OcadToolbox`.
    FinishOcadToolbox,
    /// `FirstAid_OcadToolbox`.
    FirstAidOcadToolbox,
    /// `Water_OcadToolbox`.
    WaterOcadToolbox,
    /// `Crossing_OcadToolbox`.
    CrossingOcadToolbox,
    /// `Registration_OcadToolbox`.
    RegistrationOcadToolbox,
    /// `Forbidden_OcadToolbox`.
    ForbiddenOcadToolbox,
    /// `Line_OcadToolbox`.
    LineOcadToolbox,
    /// `DashedLine_OcadToolbox`.
    DashedLineOcadToolbox,
    /// `LineSpecial_OcadToolbox`.
    LineSpecialOcadToolbox,
    /// `OOB_OcadToolbox`.
    OobOcadToolbox,
    /// `Dangerous_OcadToolbox`.
    DangerousOcadToolbox,
    /// `ConstructionBoundary_OcadToolbox`.
    ConstructionBoundaryOcadToolbox,
    /// `Construction_OcadToolbox`.
    ConstructionOcadToolbox,
    /// `DescText_OcadToolbox`.
    DescTextOcadToolbox,
}

/// Embeds a toolbox icon of `data/ocad_toolbox`.
macro_rules! toolbox {
    ($name:literal) => {
        include_bytes!(concat!("../data/ocad_toolbox/", $name, "_OcadToolbox.png"))
    };
}

impl ImageResource {
    /// Every image.
    pub const ALL: [ImageResource; 22] = [
        ImageResource::LogoImage,
        ImageResource::DescLineOcadToolbox,
        ImageResource::WhiteOutOcadToolbox,
        ImageResource::NumberOcadToolbox,
        ImageResource::ControlOcadToolbox,
        ImageResource::ExchangeStartOcadToolbox,
        ImageResource::StartOcadToolbox,
        ImageResource::MapIssueOcadToolbox,
        ImageResource::FinishOcadToolbox,
        ImageResource::FirstAidOcadToolbox,
        ImageResource::WaterOcadToolbox,
        ImageResource::CrossingOcadToolbox,
        ImageResource::RegistrationOcadToolbox,
        ImageResource::ForbiddenOcadToolbox,
        ImageResource::LineOcadToolbox,
        ImageResource::DashedLineOcadToolbox,
        ImageResource::LineSpecialOcadToolbox,
        ImageResource::OobOcadToolbox,
        ImageResource::DangerousOcadToolbox,
        ImageResource::ConstructionBoundaryOcadToolbox,
        ImageResource::ConstructionOcadToolbox,
        ImageResource::DescTextOcadToolbox,
    ];

    /// The bytes of the PNG file.
    pub fn bytes(self) -> &'static [u8] {
        match self {
            ImageResource::LogoImage => include_bytes!("../data/logobkgd.png"),
            ImageResource::DescLineOcadToolbox => toolbox!("DescLine"),
            ImageResource::WhiteOutOcadToolbox => toolbox!("WhiteOut"),
            ImageResource::NumberOcadToolbox => toolbox!("Number"),
            ImageResource::ControlOcadToolbox => toolbox!("Control"),
            ImageResource::ExchangeStartOcadToolbox => toolbox!("ExchangeStart"),
            ImageResource::StartOcadToolbox => toolbox!("Start"),
            ImageResource::MapIssueOcadToolbox => toolbox!("MapIssue"),
            ImageResource::FinishOcadToolbox => toolbox!("Finish"),
            ImageResource::FirstAidOcadToolbox => toolbox!("FirstAid"),
            ImageResource::WaterOcadToolbox => toolbox!("Water"),
            ImageResource::CrossingOcadToolbox => toolbox!("Crossing"),
            ImageResource::RegistrationOcadToolbox => toolbox!("Registration"),
            ImageResource::ForbiddenOcadToolbox => toolbox!("Forbidden"),
            ImageResource::LineOcadToolbox => toolbox!("Line"),
            ImageResource::DashedLineOcadToolbox => toolbox!("DashedLine"),
            ImageResource::LineSpecialOcadToolbox => toolbox!("LineSpecial"),
            ImageResource::OobOcadToolbox => toolbox!("OOB"),
            ImageResource::DangerousOcadToolbox => toolbox!("Dangerous"),
            ImageResource::ConstructionBoundaryOcadToolbox => toolbox!("ConstructionBoundary"),
            ImageResource::ConstructionOcadToolbox => toolbox!("Construction"),
            ImageResource::DescTextOcadToolbox => toolbox!("DescText"),
        }
    }

    /// The image decoded by a bitmap loader (`LoadBitmapFromResource`); an error when the loader cannot read it.
    pub fn load(self, loader: &dyn GraphicsBitmapLoader) -> GraphicsResult<Box<dyn GraphicsBitmap>> {
        loader
            .read_bitmap_from_stream(self.bytes())?
            .ok_or_else(|| GraphicsError::NotSupported(format!("cannot decode the image resource {self:?}")))
    }
}
