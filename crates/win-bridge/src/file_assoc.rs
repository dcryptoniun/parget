//! Windows Explorer `.pg*` file association specifications (`mayank.parget.*`).

use parget_core::PackageKind;
use serde::{Deserialize, Serialize};

/// Registry file-association descriptor for a `.pg*` package extension.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileAssociationSpec {
    /// Dot-prefixed file extension (e.g., `.pgskin`).
    pub extension: String,
    /// Explorer ProgID (e.g., `mayank.parget.pgskin`).
    pub prog_id: String,
    /// Friendly type description shown in File Explorer.
    pub description: String,
    /// Content MIME type.
    pub mime_type: String,
    /// Command line invoked on double-click.
    pub open_command: String,
}

/// Generates all five `.pg*` file association specs using `mayank.parget.*` ProgIDs.
#[must_use]
pub fn pg_file_associations() -> Vec<FileAssociationSpec> {
    PackageKind::ALL
        .into_iter()
        .map(|kind| FileAssociationSpec {
            extension: format!(".{}", kind.extension()),
            prog_id: kind.prog_id().to_string(),
            description: format!("Parget {}", kind.display_name()),
            mime_type: kind.mime_type().to_string(),
            open_command: "\"parget-hub.exe\" --install \"%1\"".to_string(),
        })
        .collect()
}
