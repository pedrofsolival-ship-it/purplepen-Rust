//! The English texts of `MiscText.resx` that the view models of this crate use and that `pp_core::misc_text`
//! does not have yet (phase 5, batch 5.2c-1). Same names as in C#, in upper snake case; the values are copied
//! from `PurplePenCore/MiscText.resx` (language neutral resources). The translated resources are part of the
//! localization batch.

#![allow(non_snake_case)]

/// `MiscText.UndoWithShortcut`.
pub fn UNDO_WITH_SHORTCUT() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "UndoWithShortcut", "_Undo")
}
/// `MiscText.Undo`.
pub fn UNDO() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "Undo", "Undo")
}
/// `MiscText.RedoWithShortcut`.
pub fn REDO_WITH_SHORTCUT() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "RedoWithShortcut", "_Redo")
}
/// `MiscText.Redo`.
pub fn REDO() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "Redo", "Redo")
}
/// `MiscText.AllParts`.
pub fn ALL_PARTS() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "AllParts", "All Parts")
}
/// `MiscText.PartXOfY`.
pub fn PART_X_OF_Y() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "PartXOfY", "Part {0} (of {1})")
}
/// `MiscText.NoSymbol`.
pub fn NO_SYMBOL() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "NoSymbol", "No symbol")
}
/// `MiscText.EnterScore`.
pub fn ENTER_SCORE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "EnterScore", "Enter new score")
}
/// `MiscText.EnterCode`.
pub fn ENTER_CODE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "EnterCode", "Enter new code")
}
/// `MiscText.EnterDimensions`.
pub fn ENTER_DIMENSIONS() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "EnterDimensions",
        "Enter feature size\nUse / for height on a slope\nUse | for two features",
    )
}
/// `MiscText.EnterEventTitle`.
pub fn ENTER_EVENT_TITLE() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "EnterEventTitle",
        "Enter new event title\nUse | to separate lines\n(affects all courses)",
    )
}
/// `MiscText.EnterSecondaryTitle`.
pub fn ENTER_SECONDARY_TITLE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "EnterSecondaryTitle", "Enter new secondary title\nUse | to separate lines")
}
/// `MiscText.EnterCourseName`.
pub fn ENTER_COURSE_NAME() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "EnterCourseName", "Enter new course name")
}
/// `MiscText.EnterLength`.
pub fn ENTER_LENGTH() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "EnterLength",
        "Enter length in km, or leave blank to calculate automatically",
    )
}
/// `MiscText.EnterClimb`.
pub fn ENTER_CLIMB() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "EnterClimb", "Enter new climb in meters")
}
/// `MiscText.EnterSymbolText`.
pub fn ENTER_SYMBOL_TEXT() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "EnterSymbolText", "Enter new symbol meaning\n(affects all courses)")
}
/// `MiscText.EnterTextLine`.
pub fn ENTER_TEXT_LINE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "EnterTextLine", "Enter new text\nUse | to separate lines")
}
/// `MiscText.AddTextSpecialTitle`.
pub fn ADD_TEXT_SPECIAL_TITLE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "AddTextSpecialTitle", "Add Text")
}
/// `MiscText.AddTextSpecialExplanation`.
pub fn ADD_TEXT_SPECIAL_EXPLANATION() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "AddTextSpecialExplanation",
        "Enter the text you wish to place on the map. After pressing OK, drag the mouse to place the text in the desired location.",
    )
}
/// `MiscText.AddLineTitle`.
pub fn ADD_LINE_TITLE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "AddLineTitle", "Add Line")
}
/// `MiscText.AddLineExplanation`.
pub fn ADD_LINE_EXPLANATION() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "AddLineExplanation",
        "Set the appearance of the line. After pressing OK, drag the mouse to draw the line segments in the desired location.",
    )
}
/// `MiscText.AddRectangleTitle`.
pub fn ADD_RECTANGLE_TITLE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "AddRectangleTitle", "Add Rectangle")
}
/// `MiscText.AddRectangleExplanation`.
pub fn ADD_RECTANGLE_EXPLANATION() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "AddRectangleExplanation",
        "Set the appearance of the rectangle. After pressing OK, drag the mouse to place the rectangle in the desired location.",
    )
}
/// `MiscText.AddEllipseTitle`.
pub fn ADD_ELLIPSE_TITLE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "AddEllipseTitle", "Add Ellipse")
}
/// `MiscText.AddEllipseExplanation`.
pub fn ADD_ELLIPSE_EXPLANATION() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "AddEllipseExplanation",
        "Set the appearance of the ellipse. After pressing OK, drag the mouse to place the ellipse in the desired location.",
    )
}
/// `MiscText.ChangeTextTitle`.
pub fn CHANGE_TEXT_TITLE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "ChangeTextTitle", "Change Text")
}
/// `MiscText.ChangeTextSpecialExplanation`.
pub fn CHANGE_TEXT_SPECIAL_EXPLANATION() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "ChangeTextSpecialExplanation", "Enter the new text.")
}
/// `MiscText.ChangeLineAppearanceTitle`.
pub fn CHANGE_LINE_APPEARANCE_TITLE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "ChangeLineAppearanceTitle", "Change Line Appearance")
}
/// `MiscText.ChangeLineAppearanceExplanation`.
pub fn CHANGE_LINE_APPEARANCE_EXPLANATION() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "ChangeLineAppearanceExplanation",
        "Change the appearance of the line or rectangle.",
    )
}
/// `MiscText.OpenFileDialog_PurplePenFilter`.
pub fn OPEN_FILE_DIALOG_PURPLE_PEN_FILTER() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "OpenFileDialog_PurplePenFilter", "Purple Pen files|*.ppen|All files|*.*")
}
/// `MiscText.SaveFileDialog_PurplePenFilter`.
pub fn SAVE_FILE_DIALOG_PURPLE_PEN_FILTER() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "SaveFileDialog_PurplePenFilter", "Purple Pen file|*.ppen")
}
/// `MiscText.OpenImageDialog_Filter`.
pub fn OPEN_IMAGE_DIALOG_FILTER() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "OpenImageDialog_Filter",
        "Image file|*.jpg;*.jpeg;*.gif;*.png;*.bmp;*.tif;*.tiff",
    )
}
/// `MiscText.TerrainDemFilter`.
pub fn TERRAIN_DEM_FILTER() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "TerrainDemFilter", "GeoTIFF file|*.tif")
}
/// `MiscText.ChangeMapFile_FileFilter`.
pub fn CHANGE_MAP_FILE_FILE_FILTER() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "ChangeMapFile_FileFilter",
        "All map files|*.ocd;*.omap;*.xmap;*.pdf;*.jpeg;*.jpg;*.tiff;*.tif;*.bmp;*.png;*.gif|OCAD files (*.ocd)|*.ocd|Open Orienteering Mapper Files|*.omap;*.xmap|PDF files (*.pdf)|*.pdf|Image files|*.jpeg;*.jpg;*.tiff;*.tif;*.bmp;*.png;*.gif",
    )
}
/// `MiscText.PdfFilter`.
pub fn PDF_FILTER() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "PdfFilter", "PDF File|*.pdf")
}
/// `MiscText.GpxFilter`.
pub fn GPX_FILTER() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "GpxFilter", "GPX file|*.gpx")
}
/// `MiscText.SaveXmlFileDialog_Title`.
pub fn SAVE_XML_FILE_DIALOG_TITLE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "SaveXmlFileDialog_Title", "Create XML Interchange File")
}
/// `MiscText.SaveXmlFileDialog_Filter`.
pub fn SAVE_XML_FILE_DIALOG_FILTER() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "SaveXmlFileDialog_Filter",
        "IOF XML version 3.0|*.xml|IOF XML version 2.0.3|*.xml",
    )
}
/// `MiscText.TranslatedHelpWebSite` (in English: an instruction for translators, not a URL).
pub fn TRANSLATED_HELP_WEB_SITE() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "TranslatedHelpWebSite",
        "*** If there exists a web site in the translated language that contains documentation for Purple Pen, enter the URL (including http) as the translation of this item. Otherwise leave it alone.",
    )
}
/// `MiscText.TerrainNeedsOcadMap`.
pub fn TERRAIN_NEEDS_OCAD_MAP() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "TerrainNeedsOcadMap",
        "The terrain model needs an OCAD map file. This event has no OCAD map, or the map file cannot be read.",
    )
}
/// `MiscText.TerrainModelNotReady`.
pub fn TERRAIN_MODEL_NOT_READY() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "TerrainModelNotReady",
        "The terrain model of the map is not ready. Set the contour interval in Event, Terrain Model, open the Distance/Climb tab and wait until the model has been computed.",
    )
}
/// `MiscText.TerrainModelExported`.
pub fn TERRAIN_MODEL_EXPORTED() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "TerrainModelExported", "Terrain model files created:\n{0}")
}
/// `MiscText.NoUnusedControls`.
pub fn NO_UNUSED_CONTROLS() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "NoUnusedControls", "All controls are used in a course.")
}
/// `MiscText.DuplicateCourseTitle`.
pub fn DUPLICATE_COURSE_TITLE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "DuplicateCourseTitle", "Duplicate Course")
}
/// `MiscText.CoursePropertiesTitle`.
pub fn COURSE_PROPERTIES_TITLE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "CoursePropertiesTitle", "Course Properties")
}
/// `MiscText.ChangeDescriptionLanguage`.
pub fn CHANGE_DESCRIPTION_LANGUAGE() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "ChangeDescriptionLanguage",
        "The current event has textual control descriptions in {0}. Would you like to change the language of control descriptions to {1}?",
    )
}
/// The message of `ShowDirectPrintingUnavailable` (a literal in C#, not a resource).
pub const DIRECT_PRINTING_UNAVAILABLE: &str =
    "Direct printing is not yet implemented in this beta release. For now, please use the PDF creation feature.";
/// `MiscText.AutomaticLength`.
pub fn AUTOMATIC_LENGTH() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "AutomaticLength", "Automatic")
}
/// `MiscText.CourseNameRequired`.
pub fn COURSE_NAME_REQUIRED() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "CourseNameRequired", "A course name is required.")
}
/// `MiscText.CannotCreateDirectory`.
pub fn CANNOT_CREATE_DIRECTORY() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "CannotCreateDirectory",
        "Cannot create folder '{0}' for the following reason:",
    )
}
/// `MiscText.FileAlreadyExists`.
pub fn FILE_ALREADY_EXISTS() -> &'static str {
    pp_core::textos::com_recuo(
        "MiscText",
        "FileAlreadyExists",
        "File '{0}' already exists in the specified folder. Click the \"Back\" button and choose a new folder or a new event title.",
    )
}
/// `MiscText.RelayVariationExportFilter`.
pub fn RELAY_VARIATION_EXPORT_FILTER() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "RelayVariationExportFilter", "IOF XML 3.0|*.xml|Spreadsheet (CSV)|*.csv")
}

/// `MiscText.Landscape`.
pub fn LANDSCAPE() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "Landscape", "Landscape")
}

/// `MiscText.Portrait`.
pub fn PORTRAIT() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "Portrait", "Portrait")
}

/// `MiscText.Margins_All`.
pub fn MARGINS_ALL() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "Margins_All", "All: {0}")
}

/// `MiscText.Margins_LRTB`.
pub fn MARGINS_LRTB() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "Margins_LRTB", "Left: {0}, Right: {1}, Top: {2}, Bottom: {3}")
}

/// `MiscText.SixtyfourBit`.
pub fn SIXTY_FOUR_BIT() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "SixtyfourBit", "64-bit")
}
/// `MiscText.ThirtytwoBit`.
pub fn THIRTY_TWO_BIT() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "ThirtytwoBit", "32-bit")
}
/// `MiscText.StandaloneSetup`.
pub fn STANDALONE_SETUP() -> &'static str {
    pp_core::textos::com_recuo("MiscText", "StandaloneSetup", "Standalone Setup")
}
/// `MiscText_VersionLabel` of `UIText.resx` (the "Version {0}" of the About dialog).
pub const VERSION_LABEL: &str = "Version {0}";
