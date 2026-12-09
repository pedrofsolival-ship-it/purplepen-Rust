//! `LicenseDialogViewModel`: the BSD style license of Purple Pen (`PurplePenViewModels/LicenseDialogViewModel.cs`).

/// `LicenseDialogViewModel`: a fixed legal text, the same in every language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenseDialogViewModel {
    /// `BsdLicenseUrl`: the page that describes the BSD license, opened by the link of the dialog.
    pub bsd_license_url: String,
    /// `LicenseText`: the license, shown in a read-only box.
    pub license_text: String,
}

impl Default for LicenseDialogViewModel {
    fn default() -> Self {
        LicenseDialogViewModel::new()
    }
}

impl LicenseDialogViewModel {
    /// `new LicenseDialogViewModel()`.
    pub fn new() -> LicenseDialogViewModel {
        LicenseDialogViewModel {
            bsd_license_url: "http://en.wikipedia.org/wiki/BSD_License".to_string(),
            license_text: [
                "Copyright \u{00A9} 2007-2026, Peter Golde",
                "All rights reserved.",
                "",
                "Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:",
                "",
                "\u{25cf} Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.",
                "",
                "\u{25cf} Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.",
                "",
                "\u{25cf} Neither the name of Peter Golde, nor \"Purple Pen\", nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.",
                "",
                "THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS \"AS IS\" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.",
            ]
            .join("\n"),
        }
    }
}
