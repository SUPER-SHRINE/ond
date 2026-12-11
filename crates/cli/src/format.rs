use std::io::{self, Read};
use std::path::Path;

use ond_compiler_core::ond::format_source;
use ond_compiler_core::source::SourceDb;

pub fn run(path: &Path) -> Result<(), Vec<String>> {
    let input_error = |error: io::Error| vec![format!("{}: {error}", path.display())];
    let from_stdin = path == Path::new("-");
    let target = if from_stdin {
        path.to_path_buf()
    } else {
        path.canonicalize().map_err(input_error)?
    };
    let source = if from_stdin {
        let mut text = String::new();
        io::stdin()
            .lock()
            .read_to_string(&mut text)
            .map_err(input_error)?;
        text
    } else {
        std::fs::read_to_string(&target).map_err(input_error)?
    };
    let mut sources = SourceDb::default();
    let file = sources.add_file(path.to_path_buf(), source);
    let source = sources.file(file).text();
    let formatted = format_source(file, source).map_err(|diagnostics| {
        diagnostics
            .into_vec()
            .iter()
            .map(|d| d.render(&sources))
            .collect::<Vec<_>>()
    })?;
    if from_stdin || source != formatted {
        super::write(&target, formatted.as_bytes())?;
    }
    Ok(())
}
