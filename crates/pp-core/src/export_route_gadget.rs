// Copyright (c) 2006-2008, Peter Golde
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are
// met:
//
// 1. Redistributions of source code must retain the above copyright
// notice, this list of conditions and the following disclaimer.
//
// 2. Redistributions in binary form must reproduce the above copyright
// notice, this list of conditions and the following disclaimer in the
// documentation and/or other materials provided with the distribution.
//
// 3. Neither the name of Peter Golde, nor "Purple Pen", nor the names
// of its contributors may be used to endorse or promote products
// derived from this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND
// CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
// INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
// DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
// CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
// BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
// SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
// WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
// NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE
// USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY
// OF SUCH DAMAGE.

//! `ExportRouteGadget.cs` (phase 5, batch 5.2a): the files of RouteGadget, an IOF XML course file and a GIF of the
//! map covering the print areas of all courses.
//! The XML file is written by [`crate::export_xml::ExportXml`].

use crate::event_db::CourseDesignator;
use crate::export_bitmap::ExportBitmap;
use crate::export_driver::{ExportController, ExportError};
use crate::export_xml::{ExportXml, Version};
use crate::geometry::RectangleF;
use crate::gpx_file::CoordinateMapper;
use crate::graphics_target::GraphicsBitmapFormat;
use crate::map_display::{ColorModel, MapDisplay};

/// The largest width of the GIF, in pixels (`MAXPIXELWITH`).
const MAX_PIXEL_WIDTH: i32 = 2000;
/// The smallest resolution of the GIF (`MINDPI`).
const MIN_DPI: f32 = 140.0;
/// The largest resolution of the GIF (`MAXDPI`).
const MAX_DPI: f32 = 200.0;

/// Exports the files of RouteGadget (`ExportRouteGadget`).
pub struct ExportRouteGadget<'a> {
    /// The event and its print areas (`eventDB`, `controller`).
    controller: &'a ExportController,
    /// A full intensity copy of the map display, without course, print area or map crop, in CMYK (`mapDisplay`).
    map_display: MapDisplay,
}

impl<'a> ExportRouteGadget<'a> {
    /// An exporter of the event of a controller over a copy of its map display (`new ExportRouteGadget(...)`).
    pub fn new(
        controller: &'a ExportController,
        map_display: &MapDisplay,
    ) -> Result<ExportRouteGadget<'a>, ExportError> {
        let mut map_display = map_display.clone_to_full_intensity();
        map_display.set_course(None).map_err(|e| ExportError::new(e.to_string()))?;
        map_display.set_print_area(None);
        // The GIF serves all the courses: the crop of the map of the active course (not in the C#) must not show.
        map_display.set_map_crop(None);
        map_display.set_map_crop_veiled(false);
        map_display.set_color_model(ColorModel::CMYK);
        Ok(ExportRouteGadget { controller, map_display })
    }

    /// Writes the IOF XML file of version 2 or 3 over the area of all the print areas (`ExportXml`).
    pub fn export_xml(&self, xml_file_name: &str, version: i32) -> Result<(), ExportError> {
        let Some(version) = Version::from_number(version) else {
            return Err(ExportError::new(format!("Unknown XML version {version}")));
        };
        // Get the area to export.
        let map_area = self.get_all_print_areas()?;

        // Export the XML file.
        let mapper = CoordinateMapper::of_map_display(&self.map_display)?;
        ExportXml::new(self.controller.event_db(), map_area, mapper.as_ref()).write_xml(xml_file_name, version)
    }

    /// Writes the GIF of the map, with a resolution of 140 to 200 dpi and at most 2000 pixels wide (`ExportGif`).
    pub fn export_gif(&self, gif_file_name: &str) -> Result<(), ExportError> {
        // Get the area to export.
        let map_area = self.get_all_print_areas()?;

        // Export the GIF file.
        let mapper = CoordinateMapper::of_map_display(&self.map_display)?;
        let export_bitmap = ExportBitmap::new(self.map_display.clone_display());
        export_bitmap.create_bitmap_auto_dpi(
            gif_file_name,
            map_area,
            GraphicsBitmapFormat::Gif,
            MAX_PIXEL_WIDTH,
            MIN_DPI,
            MAX_DPI,
            mapper.as_ref(),
        )
    }

    /// The union of the print areas of all courses, within the map bounds; the map bounds when there are no
    /// courses (`GetAllPrintAreas`).
    fn get_all_print_areas(&self) -> Result<RectangleF, ExportError> {
        let map_bounds = self.map_display.map_bounds();
        let mut merged: Option<RectangleF> = None;
        for course_id in self.controller.event_db().all_course_ids() {
            let course_area = self.controller.get_current_print_area_rectangle(&CourseDesignator::new(course_id))?;
            merged = Some(match merged {
                None => course_area,
                Some(m) => RectangleF::union(m, course_area),
            });
        }
        // If there were no courses, use the map bounds, otherwise intersect them with the merged courses.
        Ok(match merged {
            None => map_bounds,
            Some(m) => RectangleF::intersect(m, map_bounds),
        })
    }
}
