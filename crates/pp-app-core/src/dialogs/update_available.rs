//! `UpdateAvailableDialogViewModel`: the message of the check for a new version and the download of the file.

/// `UpdateAvailableDialogViewModel`. The `DownloadRequested` event of C# is the flag read with
/// [`UpdateAvailableDialogViewModel::take_download_requested`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UpdateAvailableDialogViewModel {
    /// `Message`.
    pub message: String,
    /// `ReleaseMessage`.
    pub release_message: String,
    /// `HasDownloadableFile`.
    pub has_downloadable_file: bool,
    /// `IsDownloading`.
    pub is_downloading: bool,
    /// `StatusText`.
    pub status_text: String,
    /// `ProgressAmount`: 0 to 1, or `None` when it is not known.
    pub progress_amount: Option<f64>,
    download_requested: bool,
}

impl UpdateAvailableDialogViewModel {
    /// `IsMessageOnly`.
    pub fn is_message_only(&self) -> bool {
        !self.has_downloadable_file
    }

    /// `IsAskingToDownload`.
    pub fn is_asking_to_download(&self) -> bool {
        self.has_downloadable_file && !self.is_downloading
    }

    /// `ProgressValue`: the progress clamped between 0 and 1.
    pub fn progress_value(&self) -> f64 {
        self.progress_amount.unwrap_or(0.0).clamp(0.0, 1.0)
    }

    /// `IsIndeterminate`.
    pub fn is_indeterminate(&self) -> bool {
        self.progress_amount.is_none()
    }

    /// `CanDownload`.
    pub fn can_download(&self) -> bool {
        self.has_downloadable_file && !self.is_downloading
    }

    /// `DownloadCommand`: raises `DownloadRequested`.
    pub fn download(&mut self) {
        if self.can_download() {
            self.download_requested = true;
        }
    }

    /// Has `DownloadRequested` been raised since the last call?
    pub fn take_download_requested(&mut self) -> bool {
        std::mem::take(&mut self.download_requested)
    }
}
