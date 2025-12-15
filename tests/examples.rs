use std::{
    fs::{self, File},
    path::PathBuf,
};

use anyhow::{Context, Result};
use fits2::FitsFile;

#[test]
fn parse_example_fits_files() -> Result<()> {
    let mut files: Vec<PathBuf> = fs::read_dir("examples")
        .context("reading examples directory")?
        .filter_map(|entry| {
            entry.ok().map(|e| e.path()).filter(|path| {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("fits"))
                    .unwrap_or(false)
            })
        })
        .collect();

    files.sort();
    assert!(
        !files.is_empty(),
        "expected at least one FITS file under examples/"
    );

    for path in files {
        println!("Opening {}", path.display());
        let file = File::open(&path).with_context(|| format!("opening {}", path.display()))?;
        let fits = FitsFile::open(file)
            .with_context(|| format!("parsing FITS structure in {}", path.display()))?;
        let descriptors = fits.descriptors();
        assert!(
            !descriptors.is_empty(),
            "{} should contain at least one HDU",
            path.display()
        );

        println!("  {} HDUs detected", descriptors.len());
        for (idx, descriptor) in descriptors.iter().enumerate() {
            let layout_summary = if let Some(layout) = descriptor.data_layout() {
                format!(
                    "bitpix={}, axes={:?}, bytes={}",
                    layout.bitpix(),
                    layout.axis_lengths(),
                    layout.byte_len()
                )
            } else {
                "no image payload".to_string()
            };

            println!(
                "    HDU #{idx}: {:?} ({layout_summary})",
                descriptor.hdu_type()
            );

            assert!(
                !descriptor.header().is_empty(),
                "HDU #{idx} in {} should have a header",
                path.display()
            );
        }
    }

    Ok(())
}
