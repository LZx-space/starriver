use std::path::PathBuf;

use uuid::Uuid;

/// Resolves the location of an uploaded file.
pub trait UploadLocationResolver: Send + Sync {
    /// Returns the URL of the uploaded file.
    fn url(&self, file_name: &str) -> String;
    /// Returns the save path for the given file name.
    fn file_path(&self, file_name: &str) -> PathBuf;
    /// Returns the temp save path for the uploaded file.
    fn temp_file_path(&self, upload_id: &Uuid) -> PathBuf;
}
