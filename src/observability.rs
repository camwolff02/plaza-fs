//! Local, privacy-preserving diagnostic setup for Plaza.
//!
//! This module deliberately has no network exporter. Set `RUST_LOG` to choose local verbosity.

use std::fs::{OpenOptions, create_dir_all};
use std::io::Write;
use std::path::Path;
use tracing_subscriber::EnvFilter;

/// Installs a human-readable local subscriber once for command-line or shell processes.
///
/// Repeated calls are harmless. Sensitive user data is intentionally excluded by call sites.
pub fn init_local() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}

/// Records a small, local-only desktop diagnostic without file names or user content.
///
/// The parent directory is created on demand: on a fresh macOS profile the application
/// support directory does not exist yet, and a failed setup hook aborts the desktop app.
pub fn append_desktop_diagnostic(path: &Path, message: &str) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    writeln!(file, "{message}").map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::append_desktop_diagnostic;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};
    use tracing_subscriber::fmt::writer::MakeWriterExt;

    fn temporary_directory(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("plaza-observability-{label}-{nanos}"))
    }

    #[test]
    fn test_writer_is_available_for_scoped_diagnostics() {
        let writer =
            tracing_subscriber::fmt::TestWriter::new().with_max_level(tracing::Level::INFO);
        let subscriber = tracing_subscriber::fmt().with_writer(writer).finish();
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(operation = "test", "diagnostic")
        });
    }

    #[test]
    fn diagnostic_parent_directory_is_created_on_demand() {
        let root = temporary_directory("parent");
        let path = root.join("nested").join("diagnostics.log");
        assert!(!root.exists());
        append_desktop_diagnostic(&path, "first").expect("append diagnostic");
        append_desktop_diagnostic(&path, "second").expect("append diagnostic");
        let contents = fs::read_to_string(&path).expect("read diagnostic");
        assert_eq!(contents, "first\nsecond\n");
        fs::remove_dir_all(root).expect("cleanup diagnostic directory");
    }
}
