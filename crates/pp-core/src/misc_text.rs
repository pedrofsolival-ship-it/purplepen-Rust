//! The texts of `MiscText.resx` (neutral language, English) that the data core uses. The C# reads them from
//! localized resources; the translations are not ported in this phase.

#![allow(non_snake_case)]

/// `Control_Code`: the long name of a normal control; `{0}` is the code.
pub fn CONTROL_CODE() -> &'static str {
    crate::textos::com_recuo("MiscText", "Control_Code", "Control {0}")
}
/// `Start`.
pub fn START() -> &'static str {
    crate::textos::com_recuo("MiscText", "Start", "Start")
}
/// `Start_Short`.
pub fn START_SHORT() -> &'static str {
    crate::textos::com_recuo("MiscText", "Start_Short", "S")
}
/// `Finish`.
pub fn FINISH() -> &'static str {
    crate::textos::com_recuo("MiscText", "Finish", "Finish")
}
/// `Finish_Short`.
pub fn FINISH_SHORT() -> &'static str {
    crate::textos::com_recuo("MiscText", "Finish_Short", "F")
}
/// `MandCrossing_Long`.
pub fn MAND_CROSSING_LONG() -> &'static str {
    crate::textos::com_recuo("MiscText", "MandCrossing_Long", "Mandatory crossing point")
}
/// `MandCrossing_Medium`.
pub fn MAND_CROSSING_MEDIUM() -> &'static str {
    crate::textos::com_recuo("MiscText", "MandCrossing_Medium", "Crossing")
}
/// `MandCrossing_Short`.
pub fn MAND_CROSSING_SHORT() -> &'static str {
    crate::textos::com_recuo("MiscText", "MandCrossing_Short", "C")
}
/// `MapExchange_Long`.
pub fn MAP_EXCHANGE_LONG() -> &'static str {
    crate::textos::com_recuo("MiscText", "MapExchange_Long", "Map exchange")
}
/// `MapExchange_Medium`.
pub fn MAP_EXCHANGE_MEDIUM() -> &'static str {
    crate::textos::com_recuo("MiscText", "MapExchange_Medium", "Exchange")
}
/// `MapExchange_Short`.
pub fn MAP_EXCHANGE_SHORT() -> &'static str {
    crate::textos::com_recuo("MiscText", "MapExchange_Short", "MX")
}
/// `MapIssue_Long`.
pub fn MAP_ISSUE_LONG() -> &'static str {
    crate::textos::com_recuo("MiscText", "MapIssue_Long", "Timed Start")
}
/// `MapIssue_Medium`.
pub fn MAP_ISSUE_MEDIUM() -> &'static str {
    crate::textos::com_recuo("MiscText", "MapIssue_Medium", "Timed Start")
}
/// `MapIssue_Short`.
pub fn MAP_ISSUE_SHORT() -> &'static str {
    crate::textos::com_recuo("MiscText", "MapIssue_Short", "TS")
}
/// `CodeBadLength`: a control code must be one to three characters.
pub fn CODE_BAD_LENGTH() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "CodeBadLength",
        "A control code must be one, two, or three letters or digits.",
    )
}
/// `CodeContainsSpace`: a control code must not contain a space.
pub fn CODE_CONTAINS_SPACE() -> &'static str {
    crate::textos::com_recuo("MiscText", "CodeContainsSpace", "A control code must not contain a space.")
}
/// `CodeBeginsWithZero`: a control code should not begin with zero.
pub fn CODE_BEGINS_WITH_ZERO() -> &'static str {
    crate::textos::com_recuo("MiscText", "CodeBeginsWithZero", "A control code should not begin with zero.")
}
/// `CodeCouldBeUpsideDown`: a control code should not look like another number upside down.
pub fn CODE_COULD_BE_UPSIDE_DOWN() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "CodeCouldBeUpsideDown",
        "A control code should not look like another number when upside-down.",
    )
}
/// `AllControls`: the name of the all controls view.
pub fn ALL_CONTROLS() -> &'static str {
    crate::textos::com_recuo("MiscText", "AllControls", "All controls")
}
/// `AllVariations`: the name of the combined view of all variations.
pub fn ALL_VARIATIONS() -> &'static str {
    crate::textos::com_recuo("MiscText", "AllVariations", "All Variations")
}
/// `AppTitle`: the name of the program.
pub fn APP_TITLE() -> &'static str {
    crate::textos::com_recuo("MiscText", "AppTitle", "Purple Pen")
}
/// `AppSubtitle`: the subtitle of the logo.
pub fn APP_SUBTITLE() -> &'static str {
    crate::textos::com_recuo("MiscText", "AppSubtitle", "course setting for orienteering")
}
/// `CannotReadMap`: an OCAD map cannot be read; `{0}` is the reason.
pub fn CANNOT_READ_MAP() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "CannotReadMap",
        "Cannot read map for the following reason: '{0}' Using Optimize/Repair and re-saving in OCAD may fix problems.",
    )
}
/// `CannotReadMapOOM`: an OpenOrienteering Mapper map cannot be read; `{0}` is the reason.
pub fn CANNOT_READ_MAP_OOM() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "CannotReadMapOOM",
        "Cannot read map for the following reason: '{0}' Opening and re-saving the map in the latest version of OpenOrienteering Mapper may fix problems.",
    )
}
/// `CannotReadImageFile`: an image map cannot be read; `{0}` is the file name.
pub fn CANNOT_READ_IMAGE_FILE() -> &'static str {
    crate::textos::com_recuo("MiscText", "CannotReadImageFile", "Cannot read image file '{0}'.")
}
/// `TiffNotSupported` (not in the C#, which reads them): the TIFF files that cannot be read.
pub fn TIFF_NOT_SUPPORTED() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "TiffNotSupported",
        "Only uncompressed TIFF images with 8 bits per channel can be read. Save the image as PNG, or as an uncompressed TIFF, and try again.",
    )
}
/// `PdfConversionFailed`: the PDF converter failed.
pub fn PDF_CONVERSION_FAILED() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "PdfConversionFailed",
        "Pdfium PDF converter failed to read PDF file successfully",
    )
}
/// `CannotLoadFile`: an event file cannot be loaded; `{0}` is the file name (phase 3, batch 16c).
pub fn CANNOT_LOAD_FILE() -> &'static str {
    crate::textos::com_recuo("MiscText", "CannotLoadFile", "Cannot load '{0}' for the following reason:")
}
/// `CannotLoadMapFile`: a map file cannot be loaded; `{0}` is the file name.
pub fn CANNOT_LOAD_MAP_FILE() -> &'static str {
    crate::textos::com_recuo("MiscText", "CannotLoadMapFile", "Cannot load map file '{0}' for the following reason:")
}
/// `CannotCreateFile`: a file cannot be created; `{0}` is the file name.
pub fn CANNOT_CREATE_FILE() -> &'static str {
    crate::textos::com_recuo("MiscText", "CannotCreateFile", "Cannot create '{0}' for the following reason:")
}
/// `CannotCreateOcadFiles`: the OCAD (or KML) files cannot be created.
pub fn CANNOT_CREATE_OCAD_FILES() -> &'static str {
    crate::textos::com_recuo("MiscText", "CannotCreateOcadFiles", "Cannot create OCAD files for the following reason:")
}
/// `CannotCreateImageFiles`: the image files cannot be created.
pub fn CANNOT_CREATE_IMAGE_FILES() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "CannotCreateImageFiles",
        "Cannot create image files for the following reason:",
    )
}
/// `CannotCreatePdfs`: the PDF files cannot be created.
pub fn CANNOT_CREATE_PDFS() -> &'static str {
    crate::textos::com_recuo("MiscText", "CannotCreatePdfs", "Cannot create PDFs for the following reason:")
}
/// `GpxMustBeOcadMap`: GPX and KML export need an OCAD map.
pub fn GPX_MUST_BE_OCAD_MAP() -> &'static str {
    crate::textos::com_recuo("MiscText", "GpxMustBeOcadMap", "The map file must be an OCAD file to use GPX files.")
}
/// `GpxMustHaveRealWorldCoord`: GPX and KML export need real world coordinates.
pub fn GPX_MUST_HAVE_REAL_WORLD_COORD() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "GpxMustHaveRealWorldCoord",
        "The OCAD file must have real world coordinates defined to use GPX files.",
    )
}
/// `GpxMustHaveCoordSystem`: GPX and KML export need a coordinate system.
pub fn GPX_MUST_HAVE_COORD_SYSTEM() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "GpxMustHaveCoordSystem",
        "The OCAD file must have a coordinate system defined to use GPX files.",
    )
}
/// `GpxUnsupportedCoordSystem`: the coordinate system of the map is not supported.
pub fn GPX_UNSUPPORTED_COORD_SYSTEM() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "GpxUnsupportedCoordSystem",
        "The OCAD file uses a coordinate system that is not supported by Purple Pen.",
    )
}
/// `GpxReprojectFailure`: a point could not be reprojected to latitude and longitude.
pub fn GPX_REPROJECT_FAILURE() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "GpxReprojectFailure",
        "Could not reproject points; either the coordinate system or the real world coordinates in the OCAD map are wrong.",
    )
}
/// `ImagesMayAppearBadlyLayeredInOcad10Below`: the warning of OCAD files of version 10 and below with images.
pub fn IMAGES_MAY_APPEAR_BADLY_LAYERED_IN_OCAD10_BELOW() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "ImagesMayAppearBadlyLayeredInOcad10Below",
        "Due to limitations of the OCAD file format (in OCAD 10 and below), image objects will appear underneath courses and white out areas in the exported OCAD files. Please check the OCAD files to make sure your images appear as desired.",
    )
}
/// `BaseMapHasVisibleTemplatesThatMayNotAppear`: the warning of OCAD files of version 8 and below over a map
/// with visible templates.
pub fn BASE_MAP_HAS_VISIBLE_TEMPLATES_THAT_MAY_NOT_APPEAR() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "BaseMapHasVisibleTemplatesThatMayNotAppear",
        "The underlying OCAD map has visible template files. In OCAD 8 and below, these templates may not appear due to limitations in OCAD.",
    )
}
/// `PageTooSmall`: the page cannot hold any description or punch card (phase 4, batch 4.1).
pub fn PAGE_TOO_SMALL() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "PageTooSmall",
        "The page size is too small for any descriptions to be printed.",
    )
}
/// `CannotPrint`: printing failed; `{0}` is the title of the event.
pub fn CANNOT_PRINT() -> &'static str {
    crate::textos::com_recuo("MiscText", "CannotPrint", "Cannot print '{0}' for the following reason:")
}
/// `CancelledByUser` (batch 5.6).
pub fn CANCELLED_BY_USER() -> &'static str {
    crate::textos::com_recuo("MiscText", "CancelledByUser", "Cancelled by user")
}
/// `LiveloxNeedsMap` (not in the C#): the files for Livelox need a map.
pub fn LIVELOX_NEEDS_MAP() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "LiveloxNeedsMap",
        "The files for Livelox include an image of the map, but this event has no map loaded.",
    )
}
/// `CreatingFile` (batch 5.6): the text of the progress dialog; `{0}` is the name of the file.
pub fn CREATING_FILE() -> &'static str {
    crate::textos::com_recuo("MiscText", "CreatingFile", "Creating {0}...")
}
/// `PausePrinting`: the message of the pause after a course; `{0}` and `{1}` are the courses (kept for the user
/// interface, phase 5).
pub fn PAUSE_PRINTING() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "PausePrinting",
        "Finished printing \"{0}\". Press OK to begin printing \"{1}\".",
    )
}
/// `Version_Alpha`: `{0}` is the alpha number.
pub fn VERSION_ALPHA() -> &'static str {
    crate::textos::com_recuo("MiscText", "Version_Alpha", "Alpha {0}")
}
/// `Version_Beta`: `{0}` is the beta number.
pub fn VERSION_BETA() -> &'static str {
    crate::textos::com_recuo("MiscText", "Version_Beta", "Beta {0}")
}
/// `Version_RC`: `{0}` is the release candidate number.
pub fn VERSION_RC() -> &'static str {
    crate::textos::com_recuo("MiscText", "Version_RC", "RC {0}")
}
/// `Version_Patch`.
pub fn VERSION_PATCH() -> &'static str {
    crate::textos::com_recuo("MiscText", "Version_Patch", "Patch")
}

// Phase 5, batch 5.2a: the texts of the controller.

/// `BadClimb`.
pub fn BAD_CLIMB() -> &'static str {
    crate::textos::com_recuo("MiscText", "BadClimb", "The climb for a course must be a number 0-9999, or blank.")
}
/// `BadLength`.
pub fn BAD_LENGTH() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "BadLength",
        "The length for a course must be a number 0.1 - 99.9, or blank to calculate length automatically.",
    )
}
/// `BadScore`.
pub fn BAD_SCORE() -> &'static str {
    crate::textos::com_recuo("MiscText", "BadScore", "The points for a control must be an integer 1-999.")
}
/// `CannotAddVariation`.
pub fn CANNOT_ADD_VARIATION() -> &'static str {
    crate::textos::com_recuo("MiscText", "CannotAddVariation", "Cannot add variation.")
}
/// `CannotSaveFile`.
pub fn CANNOT_SAVE_FILE() -> &'static str {
    crate::textos::com_recuo("MiscText", "CannotSaveFile", "Cannot save '{0}' for the following reason:")
}
/// `CantRearrangeSplitControl`.
pub fn CANT_REARRANGE_SPLIT_CONTROL() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "CantRearrangeSplitControl",
        "A control that starts a fork or loop cannot be dragged to a new place in the course.",
    )
}
/// `CodeInUse`.
pub fn CODE_IN_USE() -> &'static str {
    crate::textos::com_recuo("MiscText", "CodeInUse", "The control code '{0}' is already used by another control.")
}
/// `DeleteControlFromAllControls`.
pub fn DELETE_CONTROL_FROM_ALL_CONTROLS() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "DeleteControlFromAllControls",
        "Control {0} is currently used by the following courses: {1}. Do you want to delete this control anyway?",
    )
}
/// `DeleteControlFromControlsCollection`.
pub fn DELETE_CONTROL_FROM_CONTROLS_COLLECTION() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "DeleteControlFromControlsCollection",
        "Control {0} is no longer used by any course. Do you want to delete this control from the control collection?",
    )
}
/// `DeleteMultipleControlsFromControlsCollection`.
pub fn DELETE_MULTIPLE_CONTROLS_FROM_CONTROLS_COLLECTION() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "DeleteMultipleControlsFromControlsCollection",
        "Controls {0} are no longer used by any course. Do you want to delete these controls from the control collection?",
    )
}
/// `MapFileChanged`.
pub fn MAP_FILE_CHANGED() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "MapFileChanged",
        "Another program has changed the map file \"{0}\". Purple Pen will now reload the map.",
    )
}
/// `MapFileDeleted`.
pub fn MAP_FILE_DELETED() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "MapFileDeleted",
        "The map file \"{0}\" has been deleted. Please try to restore the map file, then press \"Ok\".",
    )
}
/// `MissingMapFile`.
pub fn MISSING_MAP_FILE() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "MissingMapFile",
        "The map file \"{0}\" could not be found.\n\nMost likely, the map file has been moved or deleted, or the Purple Pen file has been moved (possibly to a different computer). The map file must be present every time the Purple Pen event file is loaded. If you send a Purple Pen event file to another person, be sure that person has a copy of the map file also.\n\nAfter pressing OK, try to find a copy of the map file on your computer.",
    )
}
/// `OCAD`.
pub fn OCAD() -> &'static str {
    crate::textos::com_recuo("MiscText", "OCAD", "OCAD")
}
/// `OpenOrienteeringMapper`.
pub fn OPEN_ORIENTEERING_MAPPER() -> &'static str {
    crate::textos::com_recuo("MiscText", "OpenOrienteeringMapper", "OOM")
}
/// `SaveChanges`.
pub fn SAVE_CHANGES() -> &'static str {
    crate::textos::com_recuo("MiscText", "SaveChanges", "Do you want to save the changes you made to '{0}'?")
}
/// `TooManyVariations`.
pub fn TOO_MANY_VARIATIONS() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "TooManyVariations",
        "Too many total variations in this course. The number of distinct variations is limited to {0}.",
    )
}
/// `VariationAlreadyExists`.
pub fn VARIATION_ALREADY_EXISTS() -> &'static str {
    crate::textos::com_recuo("MiscText", "VariationAlreadyExists", "A variation already exists at this control.")
}
/// `VariationMustSelectControl`.
pub fn VARIATION_MUST_SELECT_CONTROL() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "VariationMustSelectControl",
        "A control or leg must be selected to add a variation.",
    )
}
/// `VariationNotFinish`.
pub fn VARIATION_NOT_FINISH() -> &'static str {
    crate::textos::com_recuo("MiscText", "VariationNotFinish", "A variation cannot be added to a finish control.")
}
/// `VariationNotInAllControls`.
pub fn VARIATION_NOT_IN_ALL_CONTROLS() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "VariationNotInAllControls",
        "A variation cannot be added to the All Controls view.",
    )
}
/// `VariationNotInScoreCourse`.
pub fn VARIATION_NOT_IN_SCORE_COURSE() -> &'static str {
    crate::textos::com_recuo("MiscText", "VariationNotInScoreCourse", "A variation cannot be added to a score course.")
}
/// `VariationNotLastControl`.
pub fn VARIATION_NOT_LAST_CONTROL() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "VariationNotLastControl",
        "A variation cannot be added to the last control. Add a finish control first.",
    )
}
/// `RustOnlyDataWarning` (new in Rust).
pub fn RUST_ONLY_DATA_WARNING() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "RustOnlyDataWarning",
        "This event has data that the original Purple Pen (C#) does not know: {0}. If someone saves the event with that program, these data are lost without a warning.\n\nEach time you save the event here, a copy with these data is kept in the same folder:\n{1}",
    )
}
/// `RustOnlyDataCopyFailed` (new in Rust).
pub fn RUST_ONLY_DATA_COPY_FAILED() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "RustOnlyDataCopyFailed",
        "This event has data that the original Purple Pen (C#) does not know: {0}. If someone saves the event with that program, these data are lost without a warning.\n\nThe event was saved, but the copy that protects these data could not be written:\n{1}",
    )
}
/// `RustOnlyDataLost` (new in Rust).
pub fn RUST_ONLY_DATA_LOST() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "RustOnlyDataLost",
        "This event no longer has the data that only this program knows (route choices, map crops, terrain or rotated items). It was probably saved with the original Purple Pen (C#).\n\nThe last copy with these data was kept in:\n{0}",
    )
}
/// `RustOnlyDataRoutes` (new in Rust).
pub fn RUST_ONLY_DATA_ROUTES() -> &'static str {
    crate::textos::com_recuo("MiscText", "RustOnlyDataRoutes", "route choices ({0})")
}
/// `RustOnlyDataCrops` (new in Rust).
pub fn RUST_ONLY_DATA_CROPS() -> &'static str {
    crate::textos::com_recuo("MiscText", "RustOnlyDataCrops", "map crops ({0})")
}
/// `RustOnlyDataTerrain` (new in Rust).
pub fn RUST_ONLY_DATA_TERRAIN() -> &'static str {
    crate::textos::com_recuo("MiscText", "RustOnlyDataTerrain", "the terrain settings")
}
/// `RustOnlyDataTurned` (new in Rust).
pub fn RUST_ONLY_DATA_TURNED() -> &'static str {
    crate::textos::com_recuo("MiscText", "RustOnlyDataTurned", "rotated items ({0})")
}
/// `RobotoFontsMissing` (new in Rust).
pub fn ROBOTO_FONTS_MISSING() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "RobotoFontsMissing",
        "The files were created, but the \"Roboto\" and \"Roboto Condensed\" fonts are not all installed on this computer. OCAD and OpenOrienteering Mapper may show the control numbers and descriptions with another font.\n\nTo avoid this, install the Roboto files of the \"fonts\" folder of Purple Pen, here and on any other computer where the files will be opened.",
    )
}
/// `WindowFailed` (new in Rust).
pub fn WINDOW_FAILED() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "WindowFailed",
        "Purple Pen can no longer draw its window and has to close. There were no unsaved changes, or they could not be kept.\n\nThe details are in the file PurplePen-crash.log of the temporary folder.",
    )
}
/// `WindowFailedWithCopy` (new in Rust).
pub fn WINDOW_FAILED_WITH_COPY() -> &'static str {
    crate::textos::com_recuo(
        "MiscText",
        "WindowFailedWithCopy",
        "Purple Pen can no longer draw its window and has to close. The unsaved changes were kept in:\n{0}\n\nDo you want to open Purple Pen again with them?",
    )
}
