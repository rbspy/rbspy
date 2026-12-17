use anyhow::{anyhow, Context, Result};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn generate_ruby_bindings(
    ruby_source_path: std::path::PathBuf,
    version_tag: &str,
    output_filename: Option<&str>,
) -> Result<()> {
    prepare_ruby_source(&ruby_source_path, version_tag)
        .context("prepare ruby source repository")?;

    let work_path = tempfile::tempdir().context("create work directory")?;
    log::info!(
        "Working directory path is {}",
        work_path.path().to_string_lossy()
    );
    let wrapper_path = prepare_ruby_headers(work_path.path(), &ruby_source_path, version_tag)
        .context("prepare ruby headers")?;

    let bindings = bindgen::builder()
        .allowlist_type("imemo_type")
        .allowlist_type("iseq_insn_info_entry")
        .allowlist_type("RArray")
        .allowlist_type("RClass_and_rb_classext_t")
        .allowlist_type("rb_classext_t")
        .allowlist_type("rb_control_frame_struct")
        .allowlist_type("rb_execution_context_struct")
        .allowlist_type("rb_id_serial_t")
        .allowlist_type("rb_iseq_constant_body")
        .allowlist_type("rb_iseq_location_struct")
        .allowlist_type("rb_iseq_struct")
        .allowlist_type("rb_method_entry_struct")
        .allowlist_type("rb_ractor_struct")
        .allowlist_type("rb_thread_struct")
        .allowlist_type("rb_thread_t")
        .allowlist_type("rb_thread_struct")
        .allowlist_type("RString")
        .allowlist_type("ruby_method_ids")
        .allowlist_type("ruby_fl_type")
        .allowlist_type("ruby_fl_ushift")
        .allowlist_type("ruby_id_types")
        .allowlist_type("VALUE")
        .allowlist_type("vm_svar")
        .clang_args(vec![
            "-fdeclspec".to_string(),
            format!("-I{}", work_path.path().join("include").to_string_lossy()),
            format!("-I{}", work_path.path().join("ruby").to_string_lossy()),
            format!("-I{}", work_path.path().to_string_lossy()),
        ])
        .header(wrapper_path.to_string_lossy())
        .impl_debug(true)
        .merge_extern_blocks(true)
        .layout_tests(false)
        // Skip deriving Debug as a workaround for https://github.com/rust-lang/rust-bindgen/issues/2221
        .no_debug("iseq_catch_table")
        .no_debug("rb_method_definition_struct")
        .generate_comments(false)
        .generate();
    let bindings = match bindings {
        Ok(bindings) => bindings,
        Err(_) => Err(anyhow::anyhow!("couldn't generate bindings"))?,
    };

    let version_number = version_tag.trim_start_matches("v");
    let default_filename = format!("ruby_{}.rs", version_number.replace(".", "_"));
    let output_filename = output_filename.unwrap_or(default_filename.as_str());
    let bindings_path = format!("ruby-structs/src/{}", output_filename);
    std::fs::create_dir_all("ruby-structs/src")?;
    bindings.write_to_file(&bindings_path)?;

    postprocess_bindings(&PathBuf::from(bindings_path.clone()))?;

    eprintln!("Wrote bindings to {}", bindings_path);
    Ok(())
}

/// Downloads the ruby source code, configures it, and builds the headers we need
fn prepare_ruby_source(path: &Path, version_tag: &str) -> Result<()> {
    if std::fs::create_dir(path).is_ok() {
        if Command::new("git")
            .arg("--version")
            .stdout(Stdio::null())
            .status()
            .is_ok()
        {
            let status = Command::new("git")
                .args(vec![
                    "clone",
                    "https://github.com/ruby/ruby.git",
                    "--depth",
                    "1",
                    "--branch",
                    version_tag,
                    &path.to_string_lossy(),
                ])
                .status()?;
            if !status.success() {
                return Err(anyhow!("git clone failed"));
            }
        } else {
            return Err(anyhow!(
                "git does not appear to be installed, so can't clone ruby source"
            ));
        }
    }

    let status = Command::new("git")
        .args(vec!["fetch"])
        .current_dir(path)
        .status()
        .context("fetch latest tags from ruby repository")?;
    if !status.success() {
        return Err(anyhow!(
            "failed to fetch latest tags from ruby repository ({})",
            status
        ));
    }

    let status = Command::new("git")
        .args(vec!["clean", "-dfx"])
        .current_dir(path)
        .status()
        .context("clean ruby working copy")?;
    if !status.success() {
        return Err(anyhow!("failed to clean ruby working copy ({})", status));
    }

    let status = Command::new("autoreconf")
        .arg("--install")
        .current_dir(path)
        .status()
        .context("generate ruby configure script")?;
    if !status.success() {
        return Err(anyhow!(
            "failed to generate ruby configure script ({})",
            status
        ));
    }

    let status = Command::new("sh")
        .args(vec!["./configure", "--disable-install-doc"])
        .current_dir(path)
        .status()
        .context("configure ruby build")?;
    if !status.success() {
        return Err(anyhow!("failed to configure ruby build ({})", status));
    }

    // Build only the headers ("includes") to save time
    let status = Command::new("make")
        .args(vec!["-j4", "incs"])
        .current_dir(path)
        .status()
        .context("build ruby includes")?;
    if !status.success() {
        return Err(anyhow!("failed to build ruby includes ({})", status));
    }

    Ok(())
}

/// Copies any ruby headers we need to the given path
fn prepare_ruby_headers(
    path: &Path,
    ruby_source_path: &Path,
    version_tag: &str,
) -> Result<PathBuf> {
    let clean_version = version_tag
        .trim_start_matches("v")
        .replace("_551", "") // ruby 1.9
        .replace("_648", "") // ruby 2.0
        .replace("_", ".");
    let version = semver::Version::parse(&clean_version)?;

    copy_dir_recursive(ruby_source_path.join("include"), path.join("include"))?;
    let _ = copy_dir_recursive(ruby_source_path.join("internal"), path.join("internal"));
    let _ = copy_dir_recursive(ruby_source_path.join("ccan"), path.join("ccan"));

    if version >= semver::Version::new(3, 3, 0) {
        copy_dir_recursive(ruby_source_path.join("prism"), path.join("prism"))?;
        std::fs::File::create(path.join("prism_compile.h"))?;
    }

    let config_path = find_file(ruby_source_path.join(".ext"), &PathBuf::from("config.h"))?;
    log::info!("Found config.h at {}", config_path.to_string_lossy());
    std::fs::create_dir(path.join("ruby"))?;
    std::fs::copy(config_path, path.join("ruby").join("config.h"))?;

    let exclude_headers = ["prism_compile.h"];
    for entry in std::fs::read_dir(ruby_source_path)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_file()
            && entry.file_name().to_string_lossy().ends_with(".h")
            && !exclude_headers.contains(&entry.file_name().to_str().unwrap())
        {
            std::fs::copy(entry.path(), path.join(entry.file_name()))?;
        }
    }

    let wrapper_path = path.join("wrapper.h");
    let mut wrapper = std::fs::File::create(&wrapper_path)?;
    writeln!(wrapper, "#define RUBY_JMP_BUF sigjmp_buf")?;
    writeln!(wrapper, "#include \"{}/vm_core.h\"", path.to_string_lossy())?;
    if version >= semver::Version::new(3, 0, 0) {
        writeln!(
            wrapper,
            "#include \"{}/ractor_core.h\"",
            path.to_string_lossy()
        )?;
    }
    if version >= semver::Version::new(3, 3, 0) {
        writeln!(
            wrapper,
            "#include \"{}/internal/class.h\"",
            path.to_string_lossy()
        )?;
        writeln!(
            wrapper,
            "#include \"{}/prism/options.h\"",
            path.to_string_lossy()
        )?;
    }
    writeln!(wrapper, "#include \"{}/iseq.h\"", path.to_string_lossy())?;

    Ok(wrapper_path)
}

/// Adjust generated bindings for cross-platform compilation and process-memory reads.
fn postprocess_bindings(path: &Path) -> Result<()> {
    fn regex_replace(expr: &str, path: &Path) -> Result<()> {
        let status = Command::new("perl")
            .args(vec!["-pi", "-e", expr, &path.to_string_lossy()])
            .status()
            .context("postprocess ruby bindings")?;
        if !status.success() {
            return Err(anyhow!("failed to postprocess ruby bindings ({})", status));
        }

        Ok(())
    }

    // Work around types that won't compile on Windows targets.
    regex_replace("s/::std::os::raw::c_ulong;/usize;/g", path)?;
    regex_replace("s/63u8\\) as u64/63u8\\) as usize/g", path)?;
    regex_replace("s/let val: u64 =/let val: usize =/g", path)?;
    regex_replace("s/let num_entries: u64 =/let num_entries: usize =/g", path)?;

    // On every platform, C `_Bool` maps to Rust `bool`, but memory copied from
    // another process can contain any byte. Use `u8` because it accepts every value.
    // See https://github.com/benfred/remoteprocess/pull/129.
    regex_replace(
        r"s/^(\h*pub\h+(?:r#)?[A-Za-z_][A-Za-z_0-9]*\h*):\h*bool\h*,\h*$/$1: u8,/",
        path,
    )?;

    Ok(())
}

// Helper functions

fn find_file(haystack: impl AsRef<Path>, needle: &Path) -> Result<PathBuf> {
    let haystack = haystack.as_ref();
    find_file_in(haystack, needle)?.ok_or_else(|| {
        anyhow!(
            "couldn't locate {} under {}",
            needle.display(),
            haystack.display()
        )
    })
}

fn find_file_in(dir: &Path, needle: &Path) -> std::io::Result<Option<PathBuf>> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        log::debug!("find_file: considering {}", entry.path().to_string_lossy());
        if ty.is_dir() {
            if let Some(found) = find_file_in(&entry.path(), needle)? {
                return Ok(Some(found));
            }
        } else if ty.is_file() && entry.file_name() == needle {
            return Ok(Some(entry.path()));
        }
    }

    Ok(None)
}

// https://stackoverflow.com/a/65192210
fn copy_dir_recursive(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> std::io::Result<()> {
    std::fs::create_dir_all(&dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_recursive(entry.path(), dst.as_ref().join(entry.file_name()))?;
        } else {
            std::fs::copy(entry.path(), dst.as_ref().join(entry.file_name()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{find_file, postprocess_bindings};
    use std::path::Path;

    #[test]
    fn postprocess_bool_fields_accepts_horizontal_whitespace() -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("bindings.rs");
        for (input, expected) in [
            ("pub enabled:bool,\n", "pub enabled: u8,\n"),
            ("  pub Flag_2 :  bool ,  \n", "  pub Flag_2 : u8,\n"),
            ("\tpub\tr#type\t:\tbool\t,\t\n", "\tpub\tr#type\t: u8,\n"),
            ("        pub _enabled: bool,", "        pub _enabled: u8,"),
            ("\n\tpub enabled: bool,\n\n", "\n\tpub enabled: u8,\n\n"),
        ] {
            std::fs::write(&path, input)?;
            postprocess_bindings(&path)?;
            assert_eq!(std::fs::read_to_string(&path)?, expected, "{input:?}");
            postprocess_bindings(&path)?;
            assert_eq!(std::fs::read_to_string(&path)?, expected, "{input:?}");
        }
        Ok(())
    }

    #[test]
    fn postprocess_bool_fields_preserves_methods_and_is_idempotent() -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("bindings.rs");
        let input = r#"pub struct Example {
    pub enabled: bool,
    pub Flag_2: bool,
    pub r#type: bool,
    pub count: u8,
}
impl Example {
    pub fn set_bit(&mut self, index: usize, val: bool) {}
    pub fn enabled(&self) -> bool { true }
}
"#;
        let expected = r#"pub struct Example {
    pub enabled: u8,
    pub Flag_2: u8,
    pub r#type: u8,
    pub count: u8,
}
impl Example {
    pub fn set_bit(&mut self, index: usize, val: bool) {}
    pub fn enabled(&self) -> bool { true }
}
"#;
        std::fs::write(&path, input)?;

        postprocess_bindings(&path)?;
        assert_eq!(std::fs::read_to_string(&path)?, expected);

        postprocess_bindings(&path)?;
        assert_eq!(std::fs::read_to_string(&path)?, expected);
        Ok(())
    }

    #[test]
    fn find_file_searches_past_directories_without_a_match() -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        for name in ["a", "b", "c", "d"] {
            std::fs::create_dir_all(directory.path().join(name).join("empty"))?;
        }
        let nested = directory.path().join("x86_64-linux").join("ruby");
        std::fs::create_dir_all(&nested)?;
        std::fs::write(nested.join("config.h"), "")?;

        let found = find_file(directory.path(), Path::new("config.h"))?;
        assert_eq!(found, nested.join("config.h"));
        Ok(())
    }

    #[test]
    fn find_file_errors_when_missing() -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        std::fs::create_dir_all(directory.path().join("a").join("b"))?;
        assert!(find_file(directory.path(), Path::new("config.h")).is_err());
        Ok(())
    }
}
