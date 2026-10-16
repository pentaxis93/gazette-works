//! Recording a source: the role names the public address and what the source
//! is; the runtime keeps the copy, derives the revision and stamps the time.

use super::args::RecordSource;
use super::{Problems, ToolContext, write_output};
use crate::day::reporting::is_png;
use crate::handover::{SourceDescriptor, check_public_url};
use crate::interview::MARKER;
use crate::json;
use crate::png_check;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Where the tool keeps the copies it makes, under the output's `sources/`,
/// apart from the descriptors acceptance reads at the top of `sources/`.
const COPIES: &str = "files";

/// The invocation-directory file mapping each original path to its retained
/// copy, so the same file recorded again keeps its name.
const ORIGINS: &str = "retained.json";

/// Records one source: checks what the role gave, keeps the copy under
/// `sources/`, stamps the time, writes the descriptor and names what the
/// shift still owes.
pub fn record_source(
    context: &ToolContext,
    args: RecordSource,
) -> std::result::Result<String, Problems> {
    let mut problems = Vec::new();
    if let Err(problem) = check_public_url(&args.public_url) {
        problems.push(problem);
    }
    if args.description.trim().is_empty() {
        problems.push("the source descriptor's description must be nonblank text".into());
    }
    if args
        .revision
        .as_ref()
        .is_some_and(|revision| revision.trim().is_empty())
    {
        problems.push("the source descriptor's revision must be nonblank text".into());
    }
    let (original, bytes) = match locate(context, &args.file) {
        Ok(found) => found,
        Err(problem) => {
            problems.push(problem);
            return Err(problems);
        }
    };
    if !problems.is_empty() {
        return Err(problems);
    }
    let retained = retain(context, &original, &bytes)?;
    let outside = fs::canonicalize(&context.output)
        .map(|output| !original.starts_with(output))
        .unwrap_or(true);
    let revision = args
        .revision
        .clone()
        .or_else(|| outside.then(|| derive_revision(&original)).flatten());
    let captured_at = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|error| vec![format!("cannot format the capture time: {error}")])?;
    let description = args.description.clone();
    let mut descriptor = args.into_descriptor(captured_at, retained.clone());
    descriptor.revision = revision;
    let name = format!(
        "{}.json",
        retained.trim_start_matches("sources/").replace('/', "--")
    );
    write_output(
        context,
        &format!("sources/{name}"),
        &json::to_bytes(&descriptor),
    )?;
    let mut text = format!("recorded {description} as sources/{name}");
    let owed = unrecorded(context);
    if !owed.is_empty() {
        text.push_str(&format!(
            "\nfiles under sources/ with no descriptor yet: {}",
            owed.join(", ")
        ));
    }
    Ok(text)
}

/// The regular file the role named, as a canonical path, and its bytes.
fn locate(context: &ToolContext, file: &str) -> std::result::Result<(PathBuf, Vec<u8>), String> {
    let given = Path::new(file);
    let candidates: Vec<PathBuf> = if given.is_absolute() {
        vec![given.to_path_buf()]
    } else {
        let mut candidates = vec![context.output.join(given)];
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join(given));
        }
        candidates
    };
    let Some(path) = candidates
        .iter()
        .find(|candidate| fs::symlink_metadata(candidate).is_ok())
    else {
        return Err(format!("{file} is missing"));
    };
    let canonical = fs::canonicalize(path).map_err(|_| format!("{file} is not a regular file"))?;
    if !canonical.is_file() {
        return Err(format!("{file} is not a regular file"));
    }
    if canonical
        .ancestors()
        .skip(1)
        .any(|directory| directory.join(MARKER).is_file())
    {
        return Err(format!(
            "{file} is interview material, which cannot be a source; capture the underlying record instead"
        ));
    }
    let bytes = fs::read(&canonical).map_err(|error| format!("{file}: {error}"))?;
    if is_png(file) {
        png_check::check(&bytes).map_err(|problem| format!("{file}: {problem}"))?;
    }
    Ok((canonical, bytes))
}

/// The retained copy's path relative to the output directory. A regular file
/// already under `sources/` stays where it is, unless it sits at the top of
/// `sources/` with a `.json` name, where acceptance reads descriptors; that
/// file and any file from elsewhere is copied under `sources/files/`. The
/// same original keeps its name across calls; another original sharing the
/// name gets the name with a digest of its path.
fn retain(
    context: &ToolContext,
    original: &Path,
    bytes: &[u8],
) -> std::result::Result<String, Problems> {
    let sources = context.output.join("sources");
    let copies = sources.join(COPIES);
    fs::create_dir_all(&copies)
        .map_err(|error| vec![format!("cannot create sources/{COPIES}/: {error}")])?;
    let sources_canonical = fs::canonicalize(&sources)
        .map_err(|error| vec![format!("cannot resolve sources/: {error}")])?;
    let mut descriptor_place = false;
    if let Ok(inside) = original.strip_prefix(&sources_canonical) {
        let at_top = inside.components().count() == 1;
        let json = inside.extension().is_some_and(|ext| ext == "json");
        if !(at_top && json) {
            return Ok(format!("sources/{}", inside.display()));
        }
        descriptor_place = true;
    }
    let mut origins = origins(context);
    let key = original.display().to_string();
    let name = match origins.get(&key) {
        Some(name) => name.clone(),
        None => {
            let base = original
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "source".to_string());
            let taken = |name: &str| origins.values().any(|used| used == name);
            if taken(&base) {
                format!("{base}-{}", &json::sha256_hex(key.as_bytes())[..8])
            } else {
                base
            }
        }
    };
    let path = copies.join(&name);
    replace_file(&path, bytes)
        .map_err(|error| vec![format!("cannot write sources/{COPIES}/{name}: {error}")])?;
    if descriptor_place {
        fs::remove_file(original).map_err(|error| {
            vec![format!(
                "cannot move {} out of the descriptors' place: {error}",
                original.display()
            )]
        })?;
    }
    origins.insert(key, name.clone());
    let invocation = context.output.parent().unwrap_or(&context.output);
    fs::write(invocation.join(ORIGINS), json::to_bytes(&origins))
        .map_err(|error| vec![format!("cannot record the retained copies: {error}")])?;
    Ok(format!("sources/{COPIES}/{name}"))
}

/// The copies this invocation has made, keyed by original path.
fn origins(context: &ToolContext) -> BTreeMap<String, String> {
    let invocation = context.output.parent().unwrap_or(&context.output);
    fs::read(invocation.join(ORIGINS))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes a regular file at `path`, replacing whatever is there, a symbolic
/// link included, so nothing is written through a link to elsewhere.
pub(crate) fn replace_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && (meta.file_type().is_symlink() || !meta.is_file())
    {
        if meta.is_dir() {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }
    }
    fs::write(path, bytes)
}

/// The commit a file inside a git work tree was taken at.
fn derive_revision(original: &Path) -> Option<String> {
    let directory = original.parent()?;
    let bytes = crate::git::git(directory, &["rev-parse", "HEAD"]).ok()?;
    let text = String::from_utf8(bytes).ok()?.trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// Files under `sources/`, relative to it, that no descriptor names: every
/// file below the top, and a top-level `.json` file that is not a descriptor.
fn unrecorded(context: &ToolContext) -> Vec<String> {
    let sources = context.output.join("sources");
    let mut files = Vec::new();
    walk(&sources, &sources, &mut files);
    let mut recorded = Vec::new();
    let mut descriptors = Vec::new();
    for file in &files {
        if !file.contains('/')
            && file.ends_with(".json")
            && let Ok(bytes) = fs::read(sources.join(file))
            && let Ok(descriptor) = SourceDescriptor::parse(&bytes)
        {
            recorded.push(descriptor.file);
            descriptors.push(file.clone());
        }
    }
    files
        .into_iter()
        .filter(|file| !descriptors.contains(file))
        .filter(|file| {
            !recorded
                .iter()
                .any(|named| named == &format!("sources/{file}"))
        })
        .collect()
}

fn walk(root: &Path, directory: &Path, files: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            walk(root, &path, files);
        } else if path.is_file()
            && let Ok(relative) = path.strip_prefix(root)
        {
            files.push(relative.to_string_lossy().into_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::day::reporting::accept_sources;
    use crate::tools::ShiftKind;
    use crate::tools::test_support::context;
    use std::process::Command;

    fn record(context: &ToolContext, file: &str) -> Result<String, Problems> {
        record_source(
            context,
            RecordSource {
                public_url: "https://example.org/a".into(),
                description: "A record".into(),
                file: file.into(),
                revision: None,
            },
        )
    }

    fn descriptor(context: &ToolContext, name: &str) -> SourceDescriptor {
        let bytes = fs::read(context.output.join("sources").join(name)).unwrap();
        SourceDescriptor::parse(&bytes).unwrap()
    }

    #[test]
    fn a_source_inside_the_output_is_recorded_with_a_stamped_time() {
        let (dir, context) = context(ShiftKind::Report);
        fs::create_dir_all(context.output.join("sources")).unwrap();
        fs::write(context.output.join("sources/a.txt"), b"a").unwrap();
        let text = record(&context, "sources/a.txt").unwrap();
        assert!(
            text.starts_with("recorded A record as sources/a.txt.json"),
            "{text}"
        );
        let descriptor = descriptor(&context, "a.txt.json");
        assert_eq!(descriptor.file, "sources/a.txt");
        OffsetDateTime::parse(&descriptor.captured_at, &Rfc3339).unwrap();
        assert_eq!(descriptor.revision, None);
        assert_eq!(accept_sources(&context.output).unwrap().len(), 1);
        drop(dir);
    }

    #[test]
    fn a_source_outside_the_output_is_copied_in_and_its_revision_derived() {
        let (dir, context) = context(ShiftKind::Report);
        let repo = dir.path().join("repo");
        fs::create_dir_all(&repo).unwrap();
        fs::write(repo.join("README.md"), b"readme").unwrap();
        let git = |args: &[&str]| {
            let status = Command::new("git")
                .args(["-c", "user.name=T", "-c", "user.email=t@example.org"])
                .args(args)
                .current_dir(&repo)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .output()
                .unwrap();
            assert!(
                status.status.success(),
                "{}",
                String::from_utf8_lossy(&status.stderr)
            );
            String::from_utf8(status.stdout).unwrap().trim().to_string()
        };
        git(&["init", "-q", "--initial-branch=main"]);
        git(&["add", "."]);
        git(&["-c", "commit.gpgsign=false", "commit", "-q", "-m", "Record"]);
        let head = git(&["rev-parse", "HEAD"]);
        let text = record(&context, repo.join("README.md").to_str().unwrap()).unwrap();
        assert!(
            text.starts_with("recorded A record as sources/files--README.md.json"),
            "{text}"
        );
        assert_eq!(
            fs::read(context.output.join("sources/files/README.md")).unwrap(),
            b"readme"
        );
        let descriptor = descriptor(&context, "files--README.md.json");
        assert_eq!(descriptor.file, "sources/files/README.md");
        assert_eq!(descriptor.revision.as_deref(), Some(head.as_str()));
        assert_eq!(accept_sources(&context.output).unwrap().len(), 1);
    }

    #[test]
    fn a_file_inside_the_output_but_outside_sources_is_copied_in() {
        let (dir, context) = context(ShiftKind::Report);
        fs::write(context.output.join("note.txt"), b"note").unwrap();
        record(&context, "note.txt").unwrap();
        assert_eq!(
            fs::read(context.output.join("sources/files/note.txt")).unwrap(),
            b"note"
        );
        assert_eq!(
            descriptor(&context, "files--note.txt.json").file,
            "sources/files/note.txt"
        );
        // Relative to the working directory, as a role writing from the
        // harness's directory would name it.
        let relative = context.output.join("other.txt");
        fs::write(&relative, b"other").unwrap();
        let from_cwd = pathdiff(&relative);
        record(&context, &from_cwd).unwrap();
        assert!(context.output.join("sources/files/other.txt").is_file());
        drop(dir);
    }

    fn pathdiff(path: &Path) -> String {
        let cwd = std::env::current_dir().unwrap();
        match path.strip_prefix(&cwd) {
            Ok(relative) => relative.to_string_lossy().into_owned(),
            Err(_) => {
                let ups = cwd.components().count();
                let mut text = "../".repeat(ups);
                text.push_str(path.to_string_lossy().trim_start_matches('/'));
                text
            }
        }
    }

    #[test]
    fn a_json_source_is_kept_where_acceptance_reads_no_descriptor() {
        let (dir, context) = context(ShiftKind::Report);
        fs::write(dir.path().join("package.json"), b"{\"name\":\"x\"}").unwrap();
        let text = record(&context, dir.path().join("package.json").to_str().unwrap()).unwrap();
        assert!(
            text.starts_with("recorded A record as sources/files--package.json.json"),
            "{text}"
        );
        assert!(context.output.join("sources/files/package.json").is_file());
        // A JSON file the role put at the top of sources/ moves out of the
        // descriptors' place when it is recorded.
        fs::write(context.output.join("sources/data.json"), b"[1]").unwrap();
        record(&context, "sources/data.json").unwrap();
        assert!(!context.output.join("sources/data.json").exists());
        assert_eq!(
            fs::read(context.output.join("sources/files/data.json")).unwrap(),
            b"[1]"
        );
        assert_eq!(accept_sources(&context.output).unwrap().len(), 2);
        drop(dir);
    }

    #[test]
    fn the_answer_names_a_stray_json_file_at_the_top_of_sources() {
        let (dir, context) = context(ShiftKind::Report);
        fs::create_dir_all(context.output.join("sources")).unwrap();
        fs::write(context.output.join("sources/a.txt"), b"a").unwrap();
        fs::write(context.output.join("sources/stray.json"), b"{}").unwrap();
        let text = record(&context, "sources/a.txt").unwrap();
        assert!(
            text.ends_with("files under sources/ with no descriptor yet: stray.json"),
            "{text}"
        );
        drop(dir);
    }

    #[test]
    fn a_symlink_planted_where_the_copy_goes_is_replaced_by_a_regular_file() {
        let (dir, context) = context(ShiftKind::Report);
        fs::create_dir_all(context.output.join("sources/files")).unwrap();
        let target = dir.path().join("elsewhere.txt");
        std::os::unix::fs::symlink(&target, context.output.join("sources/files/x.txt")).unwrap();
        fs::write(dir.path().join("x.txt"), b"x").unwrap();
        record(&context, dir.path().join("x.txt").to_str().unwrap()).unwrap();
        let meta = fs::symlink_metadata(context.output.join("sources/files/x.txt")).unwrap();
        assert!(meta.is_file() && !meta.file_type().is_symlink());
        assert!(!target.exists());
        // A symlink inside sources/ to a file elsewhere is recorded as a
        // regular copy, which acceptance reads.
        std::os::unix::fs::symlink(
            dir.path().join("x.txt"),
            context.output.join("sources/linked.txt"),
        )
        .unwrap();
        let text = record(&context, "sources/linked.txt").unwrap();
        assert!(text.contains("sources/files--x.txt.json"), "{text}");
        assert_eq!(accept_sources(&context.output).unwrap().len(), 1);
        drop(dir);
    }

    #[test]
    fn two_sources_sharing_a_basename_keep_distinct_copies() {
        let (dir, context) = context(ShiftKind::Report);
        for (sub, bytes) in [("one", b"first".as_slice()), ("two", b"second".as_slice())] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
            fs::write(dir.path().join(sub).join("README.md"), bytes).unwrap();
            record(
                &context,
                dir.path().join(sub).join("README.md").to_str().unwrap(),
            )
            .unwrap();
        }
        assert_eq!(
            fs::read(context.output.join("sources/files/README.md")).unwrap(),
            b"first"
        );
        let origin = fs::canonicalize(dir.path().join("two/README.md")).unwrap();
        let digest = &json::sha256_hex(origin.display().to_string().as_bytes())[..8];
        let second = format!("README.md-{digest}");
        assert_eq!(
            fs::read(context.output.join("sources/files").join(&second)).unwrap(),
            b"second"
        );
        assert_eq!(
            descriptor(&context, "files--README.md.json").file,
            "sources/files/README.md"
        );
        assert_eq!(
            descriptor(&context, &format!("files--{second}.json")).file,
            format!("sources/files/{second}")
        );
        drop(dir);
    }

    #[test]
    fn two_origins_with_identical_bytes_keep_distinct_copies() {
        let (dir, context) = context(ShiftKind::Report);
        for sub in ["upstream", "fork"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
            fs::write(dir.path().join(sub).join("README.md"), b"same").unwrap();
            record_source(
                &context,
                RecordSource {
                    public_url: format!("https://example.org/{sub}"),
                    description: format!("The {sub} readme"),
                    file: dir.path().join(sub).join("README.md").display().to_string(),
                    revision: None,
                },
            )
            .unwrap();
        }
        let sources = accept_sources(&context.output).unwrap();
        assert_eq!(sources.len(), 2);
        let urls: Vec<&str> = sources
            .iter()
            .map(|(descriptor, _)| descriptor.public_url.as_str())
            .collect();
        assert!(urls.contains(&"https://example.org/upstream"), "{urls:?}");
        assert!(urls.contains(&"https://example.org/fork"), "{urls:?}");
        drop(dir);
    }

    #[test]
    fn recording_the_same_file_twice_replaces_its_descriptor() {
        let (dir, context) = context(ShiftKind::Report);
        fs::write(dir.path().join("same.txt"), b"same").unwrap();
        let path = dir.path().join("same.txt").to_string_lossy().into_owned();
        record(&context, &path).unwrap();
        fs::write(dir.path().join("same.txt"), b"changed").unwrap();
        record_source(
            &context,
            RecordSource {
                public_url: "https://example.org/a".into(),
                description: "The later description".into(),
                file: path,
                revision: None,
            },
        )
        .unwrap();
        let names: Vec<String> = fs::read_dir(context.output.join("sources"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".json"))
            .collect();
        assert_eq!(names, ["files--same.txt.json"]);
        assert_eq!(
            descriptor(&context, "files--same.txt.json").description,
            "The later description"
        );
        assert_eq!(
            fs::read(context.output.join("sources/files/same.txt")).unwrap(),
            b"changed"
        );
        drop(dir);
    }

    #[test]
    fn a_directory_a_dangling_link_and_interview_material_are_refused() {
        let (dir, context) = context(ShiftKind::Report);
        fs::create_dir_all(context.output.join("folder")).unwrap();
        let problems = record(&context, "folder").unwrap_err();
        assert_eq!(problems, ["folder is not a regular file"]);
        std::os::unix::fs::symlink("missing", context.output.join("dangling")).unwrap();
        let problems = record(&context, "dangling").unwrap_err();
        assert_eq!(problems, ["dangling is not a regular file"]);
        let interview = context.output.join("interviews/subject");
        fs::create_dir_all(interview.join("nested")).unwrap();
        fs::write(
            interview.join(crate::interview::MARKER),
            b"gazette.interview/1\n",
        )
        .unwrap();
        fs::write(interview.join("nested/transcript.md"), b"An answer.\n").unwrap();
        let problems = record(&context, "interviews/subject/nested/transcript.md").unwrap_err();
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("interview material"), "{problems:?}");
        assert!(
            !context.output.join("sources").exists()
                || fs::read_dir(context.output.join("sources"))
                    .unwrap()
                    .next()
                    .is_none()
        );
        drop(dir);
    }

    #[test]
    fn every_problem_is_listed_at_once() {
        let (dir, context) = context(ShiftKind::Report);
        let problems = record_source(
            &context,
            RecordSource {
                public_url: "http://example.org/a".into(),
                description: "  ".into(),
                file: "missing.txt".into(),
                revision: None,
            },
        )
        .unwrap_err();
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(
            problems.iter().any(|p| p.contains("public_url")),
            "{problems:?}"
        );
        assert!(
            problems.iter().any(|p| p.contains("description")),
            "{problems:?}"
        );
        assert!(
            problems
                .iter()
                .any(|p| p.contains("missing.txt is missing")),
            "{problems:?}"
        );
        drop(dir);
    }

    #[test]
    fn the_answer_names_files_without_descriptors() {
        let (dir, context) = context(ShiftKind::Report);
        fs::create_dir_all(context.output.join("sources/records")).unwrap();
        fs::write(context.output.join("sources/a.txt"), b"a").unwrap();
        fs::write(context.output.join("sources/records/b.md"), b"b").unwrap();
        let text = record(&context, "sources/a.txt").unwrap();
        assert!(
            text.ends_with("files under sources/ with no descriptor yet: records/b.md"),
            "{text}"
        );
        let text = record(&context, "sources/records/b.md").unwrap();
        assert!(
            text.starts_with("recorded A record as sources/records--b.md.json"),
            "{text}"
        );
        assert!(!text.contains("no descriptor yet"), "{text}");
        drop(dir);
    }
}
