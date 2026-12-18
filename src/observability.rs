//! Local, privacy-preserving diagnostic setup for Plaza.
//!
//! This module deliberately has no network exporter. Set `RUST_LOG` to choose local verbosity.

use std::fs::OpenOptions;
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
pub fn append_desktop_diagnostic(path: &Path, message: &str) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    writeln!(file, "{message}").map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use tracing_subscriber::fmt::writer::MakeWriterExt;

    #[test]
    fn test_writer_is_available_for_scoped_diagnostics() {
        let writer =
            tracing_subscriber::fmt::TestWriter::new().with_max_level(tracing::Level::INFO);
        let subscriber = tracing_subscriber::fmt().with_writer(writer).finish();
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(operation = "test", "diagnostic")
        });
    }
}
