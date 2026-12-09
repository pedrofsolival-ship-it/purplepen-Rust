//! The bitmap format enumeration of `IGraphicsTarget.cs` (Graphics2D).

/// The formats that a bitmap can be saved to or loaded from (`GraphicsBitmapFormat`). An implementation does
/// not necessarily support all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GraphicsBitmapFormat {
    /// No format.
    #[default]
    None,
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// GIF.
    Gif,
    /// TIFF.
    Tiff,
    /// BMP.
    Bmp,
    /// WebP.
    WebP,
    /// Some other format.
    Other,
    /// A format that could not be determined.
    Unknown,
}
