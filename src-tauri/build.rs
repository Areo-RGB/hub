use std::env;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;
use zip::ZipWriter;

fn main() {
  let runtime_source =
    resolve_runtime_source().expect("Failed to resolve desktop-runtime source directory");
  let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is not set"));
  let archive_path = out_dir.join("desktop-runtime.zip");

  create_runtime_archive(&runtime_source, &archive_path)
    .expect("Failed to create embedded runtime archive");

  let runtime_id = compute_runtime_id(&archive_path).expect("Failed to compute runtime archive id");
  println!("cargo:rustc-env=MCPHUB_EMBEDDED_RUNTIME_ID={runtime_id}");
  println!("cargo:rerun-if-changed={}", runtime_source.to_string_lossy());

  tauri_build::build()
}

fn resolve_runtime_source() -> Result<PathBuf, String> {
  let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").map_err(|error| error.to_string())?);
  let runtime_source = manifest_dir.join("..").join("desktop-runtime");
  if !runtime_source.exists() {
    return Err(format!(
      "desktop-runtime not found at {}. Run `pnpm desktop:prepare-runtime` first.",
      runtime_source.to_string_lossy()
    ));
  }
  Ok(runtime_source)
}

fn create_runtime_archive(source_dir: &Path, archive_path: &Path) -> Result<(), String> {
  if archive_path.exists() {
    fs::remove_file(archive_path).map_err(|error| error.to_string())?;
  }

  let archive_file = File::create(archive_path).map_err(|error| error.to_string())?;
  let mut zip = ZipWriter::new(archive_file);
  let options = SimpleFileOptions::default()
    .compression_method(CompressionMethod::Deflated)
    .unix_permissions(0o644);

  for entry in WalkDir::new(source_dir).follow_links(false) {
    let entry = entry.map_err(|error| error.to_string())?;
    let path = entry.path();
    if path == source_dir {
      continue;
    }

    let relative = path
      .strip_prefix(source_dir)
      .map_err(|error| error.to_string())?;
    let relative_name = relative.to_string_lossy().replace('\\', "/");

    if entry.file_type().is_dir() {
      zip
        .add_directory(format!("{relative_name}/"), options)
        .map_err(|error| error.to_string())?;
      continue;
    }

    zip
      .start_file(relative_name, options)
      .map_err(|error| error.to_string())?;
    let mut source_file = File::open(path).map_err(|error| error.to_string())?;
    let mut buffer = Vec::new();
    source_file
      .read_to_end(&mut buffer)
      .map_err(|error| error.to_string())?;
    zip.write_all(&buffer).map_err(|error| error.to_string())?;
  }

  zip.finish().map_err(|error| error.to_string())?;
  Ok(())
}

fn compute_runtime_id(path: &Path) -> Result<String, String> {
  let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
  let modified = metadata
    .modified()
    .map_err(|error| error.to_string())?
    .duration_since(std::time::UNIX_EPOCH)
    .map_err(|error| error.to_string())?
    .as_secs();
  Ok(format!("{modified}-{}", metadata.len()))
}
