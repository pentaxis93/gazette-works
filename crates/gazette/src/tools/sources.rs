//! Recording a source: the role names the public address and what the source
//! is; the runtime keeps a working copy, resolves its pointer when it has
//! one and stamps the time.

use super::args::RecordSource;
use super::{Problems, ToolContext};
use crate::day::reporting::is_png;
use crate::handover::{Pointer, SourceDescriptor, check_public_url};
use crate::interview::MARKER;
use crate::json;
use crate::png_check;
use crate::pointers::{derive_file, resolve_copy};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Where the tool keeps the copies it makes, under the output's `sources/`,
/// apart from the descriptors acceptance reads at the top of `sources/`.
const COPIES: &str = "files";

/// The invocation-directory file listing each copy the tool made, with the
/// original and the address it was recorded for, so the same source
/// recorded again keeps its copy.
const ORIGINS: &str = "retained.json";

/// One copy the tool made: the original's canonical path, the public address
/// it was recorded for and the copy's name under `sources/files/`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Origin {
    original: String,
    public_url: String,
    copy: String,
}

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
    let (original, bytes) = match locate(context, &args.file) {
        Ok(found) => found,
        Err(problem) => {
            problems.push(problem);
            return Err(problems);
        }
    };
    let outside = fs::canonicalize(&context.output)
        .map(|output| !original.starts_with(output))
        .unwrap_or(true);
    let pointer = args.object.clone().map(Pointer::from).or_else(|| {
        outside
            .then(|| derive_file(&context.newsroom, &original))
            .flatten()
    });
    if let Some(pointer) = &pointer {
        if let Err(problem) = pointer.validate() {
            problems.push(problem);
        } else {
            if let Err(problem) = resolve_copy(&context.newsroom, pointer, &bytes) {
                problems.push(problem);
            }
            match pointer {
                Pointer::File { commit: id, .. } | Pointer::Patch { revision: id, .. }
                    if !args.public_url.contains(id.as_str()) =>
                {
                    let (kind, label) = match pointer {
                        Pointer::File { .. } => ("file", "commit"),
                        _ => ("patch", "revision"),
                    };
                    problems.push(format!(
                        "the public_url must open the {kind} at {label} {id}, as the explorer's page for that {label} does, so a reader sees what the reporter saw"
                    ));
                }
                Pointer::Issue { issue, .. } if !args.public_url.contains(issue.as_str()) => {
                    problems.push(format!(
                        "the public_url must open issue {issue}, as the explorer's page for that issue does, so a reader sees what the reporter saw"
                    ));
                }
                _ => {}
            }
        }
    }
    let mut origins = origins(context);
    let place = match place(context, &original, &args.public_url, &origins) {
        Ok(place) => place,
        Err(problem) => {
            problems.push(problem);
            return Err(problems);
        }
    };
    // Acceptance checks a PNG by the retained name, so the tool does too.
    if is_png(&place.retained)
        && let Err(problem) = png_check::check(&bytes)
    {
        problems.push(format!("{}: {problem}", args.file));
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    if let Some(copy) = &place.copy {
        replace_in(&context.output, Path::new(&place.retained), &bytes)
            .map_err(|error| vec![format!("cannot write {}: {error}", place.retained)])?;
        if place.from_descriptors_place {
            fs::remove_file(&original).map_err(|error| {
                vec![format!(
                    "cannot move {} out of the descriptors' place: {error}",
                    original.display()
                )]
            })?;
        }
        let entry = Origin {
            original: original.display().to_string(),
            public_url: args.public_url.clone(),
            copy: copy.clone(),
        };
        if !origins.contains(&entry) {
            origins.push(entry);
        }
        let invocation = context.output.parent().unwrap_or(&context.output);
        fs::write(invocation.join(ORIGINS), json::to_bytes(&origins))
            .map_err(|error| vec![format!("cannot record the retained copies: {error}")])?;
    }
    let captured_at = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|error| vec![format!("cannot format the capture time: {error}")])?;
    let description = args.description.clone();
    let public_url = args.public_url.clone();
    let descriptor = args.into_descriptor(captured_at, place.retained.clone(), pointer);
    let sources = context.output.join("sources");
    let (name, replaced) = descriptor_name(&sources, &place.retained);
    replace_in(
        &context.output,
        &Path::new("sources").join(&name),
        &json::to_bytes(&descriptor),
    )
    .map_err(|error| vec![format!("cannot write sources/{name}: {error}")])?;
    let mut text = format!(
        "recorded {description} as sources/{name}, which names {}",
        place.retained
    );
    if let Some(pointer) = &descriptor.pointer {
        text.push_str(&format!(
            "; Gazette points at {} in {}",
            pointer.token(),
            pointer.repository()
        ));
    }
    if let Some(earlier) = replaced.filter(|earlier| earlier.public_url != public_url) {
        text.push_str(&format!(
            "\nsources/{name} described {}, which is no longer recorded",
            earlier.public_url
        ));
    }
    let (owed, stray, linked) = unrecorded(&sources);
    if !owed.is_empty() {
        text.push_str(&format!(
            "\nfiles under sources/ with no descriptor yet: {}",
            owed.join(", ")
        ));
    }
    for name in stray {
        text.push_str(&format!(
            "\nsources/{name} is not a source descriptor, so acceptance will refuse it; record it with record_source to move it under sources/{COPIES}/, or remove it"
        ));
    }
    for name in linked {
        text.push_str(&format!(
            "\nsources/{name} is a symbolic link, which acceptance passes over; remove it, and record the file it points to with record_source if it is a source"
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
    Ok((canonical, bytes))
}

/// Where a source is retained.
struct Place {
    /// The retained file, relative to the output directory.
    retained: String,
    /// The copy's name under `sources/files/`, when the tool copies the file.
    copy: Option<String>,
    /// Whether the original sits at the top of `sources/` with a `.json` name,
    /// where acceptance reads descriptors, and moves out when copied.
    from_descriptors_place: bool,
}

/// Where a source is retained. A regular file already under `sources/` stays
/// where it is, unless it sits at the top of `sources/` with a `.json` name;
/// that file and any file from elsewhere is copied under `sources/files/`.
fn place(
    context: &ToolContext,
    original: &Path,
    public_url: &str,
    origins: &[Origin],
) -> std::result::Result<Place, String> {
    let output = fs::canonicalize(&context.output)
        .map_err(|error| format!("cannot resolve the output directory: {error}"))?;
    let sources = output.join("sources");
    if let Ok(inside) = original.strip_prefix(&sources) {
        let at_top = inside.components().count() == 1;
        let json = inside.extension().is_some_and(|ext| ext == "json");
        if !(at_top && json) {
            return Ok(Place {
                retained: format!("sources/{}", inside.display()),
                copy: None,
                from_descriptors_place: false,
            });
        }
    }
    let copy = copy_name(&sources.join(COPIES), original, public_url, origins);
    Ok(Place {
        retained: format!("sources/{COPIES}/{copy}"),
        copy: Some(copy),
        from_descriptors_place: original.parent() == Some(sources.as_path()),
    })
}

/// The copy's name: the one this original had when recorded for the same
/// address, otherwise its file name, made distinct with a digest of the
/// original and the address when another copy or a file of the role's own
/// already holds that name.
fn copy_name(copies: &Path, original: &Path, public_url: &str, origins: &[Origin]) -> String {
    let key = original.display().to_string();
    if let Some(origin) = origins
        .iter()
        .find(|origin| origin.original == key && origin.public_url == public_url)
    {
        return origin.copy.clone();
    }
    let base = original
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "source".to_string());
    let taken = |name: &str| {
        origins.iter().any(|origin| origin.copy == name)
            || fs::symlink_metadata(copies.join(name)).is_ok()
    };
    let digest = &json::sha256_hex(format!("{key}\n{public_url}").as_bytes())[..8];
    distinct(&base, digest, taken)
}

/// `name` when it is free, otherwise `name` with `digest`, and a counter if
/// need be, before its extension.
fn distinct(name: &str, digest: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.to_string());
    let extension = path
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    let mut candidate = format!("{stem}-{digest}{extension}");
    let mut count = 2;
    while taken(&candidate) {
        candidate = format!("{stem}-{digest}-{count}{extension}");
        count += 1;
    }
    candidate
}

/// The descriptor's name at the top of `sources/`, with the descriptor it
/// replaces: the descriptor already naming the retained file, or a name
/// from the retained path that nothing at the top of `sources/` holds.
fn descriptor_name(sources: &Path, retained: &str) -> (String, Option<SourceDescriptor>) {
    for (name, descriptor) in descriptors(sources) {
        if descriptor.file == retained {
            return (name, Some(descriptor));
        }
    }
    let flat = retained.trim_start_matches("sources/").replace('/', "--");
    let digest = &json::sha256_hex(retained.as_bytes())[..8];
    let taken = |name: &str| fs::symlink_metadata(sources.join(format!("{name}.json"))).is_ok();
    let free = if taken(&flat) {
        let mut candidate = format!("{flat}-{digest}");
        let mut count = 2;
        while taken(&candidate) {
            candidate = format!("{flat}-{digest}-{count}");
            count += 1;
        }
        candidate
    } else {
        flat
    };
    (format!("{free}.json"), None)
}

/// The descriptors at the top of `sources/`, by name, in name order.
fn descriptors(sources: &Path) -> Vec<(String, SourceDescriptor)> {
    let Ok(entries) = fs::read_dir(sources) else {
        return Vec::new();
    };
    let mut found: Vec<(String, SourceDescriptor)> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !name.ends_with(".json") {
                return None;
            }
            let descriptor = SourceDescriptor::parse(&fs::read(entry.path()).ok()?).ok()?;
            Some((name, descriptor))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// The copies this invocation has made.
fn origins(context: &ToolContext) -> Vec<Origin> {
    let invocation = context.output.parent().unwrap_or(&context.output);
    fs::read(invocation.join(ORIGINS))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes a regular file at `relative` under `root`, creating the directories
/// between as real directories and replacing whatever is at the file's place,
/// a symbolic link included, so nothing is written or removed outside `root`.
pub(crate) fn replace_in(root: &Path, relative: &Path, bytes: &[u8]) -> io::Result<()> {
    let file = relative
        .file_name()
        .filter(|_| {
            matches!(
                relative.components().next_back(),
                Some(Component::Normal(_))
            )
        })
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{} names no file", relative.display()),
            )
        })?;
    let directory = real_directories(root, relative.parent().unwrap_or(Path::new("")))?;
    let path = directory.join(file);
    if let Ok(meta) = fs::symlink_metadata(&path)
        && (meta.file_type().is_symlink() || !meta.is_file())
    {
        if meta.is_dir() {
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }
    fs::write(path, bytes)
}

/// The directory `relative` under `root`, with every directory on the way
/// created as a real directory. A symbolic link or a file where a directory
/// belongs is refused.
pub(crate) fn real_directories(root: &Path, relative: &Path) -> io::Result<PathBuf> {
    let mut path = root.to_path_buf();
    let mut shown = PathBuf::new();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{} is not a plain relative path", relative.display()),
            ));
        };
        path.push(name);
        shown.push(name);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(io::Error::other(format!(
                    "{}/ is a symbolic link; the tools write only inside the output directory's own directories",
                    shown.display()
                )));
            }
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "{} is a file where a directory belongs",
                    shown.display()
                )));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => fs::create_dir(&path)?,
            Err(error) => return Err(error),
        }
    }
    Ok(path)
}

/// What under `sources/` no descriptor accounts for: every file below the
/// top, and every top-level file other than a descriptor, that no descriptor
/// names; apart, each top-level `.json` file that is not a descriptor, which
/// acceptance refuses; and each top-level `.json` symbolic link, which
/// acceptance passes over. Symbolic links to directories are not followed.
fn unrecorded(sources: &Path) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut files = Vec::new();
    walk(sources, sources, &mut files);
    let descriptors = descriptors(sources);
    let recorded: Vec<String> = descriptors
        .iter()
        .map(|(_, descriptor)| descriptor.file.clone())
        .collect();
    let mut owed = Vec::new();
    let mut stray = Vec::new();
    let mut linked = Vec::new();
    for file in files {
        if descriptors.iter().any(|(name, _)| *name == file) {
            continue;
        }
        if !file.contains('/') && file.ends_with(".json") {
            let link = fs::symlink_metadata(sources.join(&file))
                .is_ok_and(|meta| meta.file_type().is_symlink());
            if link {
                linked.push(file);
            } else {
                stray.push(file);
            }
        } else if !recorded.contains(&format!("sources/{file}")) {
            owed.push(file);
        }
    }
    (owed, stray, linked)
}

fn walk(root: &Path, directory: &Path, files: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<fs::DirEntry> = entries.flatten().collect();
    entries.sort_by_key(fs::DirEntry::path);
    for entry in entries {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            walk(root, &path, files);
        } else if (kind.is_file() || (kind.is_symlink() && path.is_file()))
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
    use crate::test_support::{
        clone_mirror, clone_plain_repository, mirror_with_cob, mirror_with_file,
    };
    use crate::tools::ShiftKind;
    use crate::tools::args::RecordedObject;
    use crate::tools::test_support::context;
    use tempfile::TempDir;

    fn record(context: &ToolContext, file: &str) -> Result<String, Problems> {
        record_source(
            context,
            RecordSource {
                public_url: "https://example.org/a".into(),
                description: "A record".into(),
                file: file.into(),
                object: None,
            },
        )
    }

    fn descriptor(context: &ToolContext, name: &str) -> SourceDescriptor {
        let bytes = fs::read(context.output.join("sources").join(name)).expect(name);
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

    fn source_args(file: &str, url: &str) -> RecordSource {
        RecordSource {
            public_url: url.into(),
            description: "The patch".into(),
            file: file.into(),
            object: None,
        }
    }

    fn context_with_mirror_checkout(path: &str) -> (TempDir, ToolContext, String, PathBuf) {
        let (dir, context) = context(ShiftKind::Report);
        let (mirror, commit) = mirror_with_file(path);
        fs::rename(
            mirror.path().join("sources"),
            context.newsroom.join("sources"),
        )
        .unwrap();
        let checkout = clone_mirror(&context.newsroom, "rad:zMirror");
        (dir, context, commit, checkout)
    }

    fn context_with_cob(kind: &str) -> (TempDir, ToolContext, String, String) {
        let (dir, context) = context(ShiftKind::Report);
        let (mirror, root, tip) =
            mirror_with_cob(&format!("refs/namespaces/z6MkSeed/refs/cobs/{kind}"), 2);
        fs::rename(
            mirror.path().join("sources"),
            context.newsroom.join("sources"),
        )
        .unwrap();
        (dir, context, root, tip)
    }

    #[test]
    fn a_file_committed_in_a_mirror_checkout_is_recorded_as_a_pointer() {
        let (dir, context, commit, checkout) = context_with_mirror_checkout("docs/guide.md");
        let url =
            format!("https://explorer.invalid/nodes/seed/rad:zMirror/tree/{commit}/docs/guide.md");
        let text = record_at(
            &context,
            checkout.join("docs/guide.md").to_str().unwrap(),
            &url,
        )
        .unwrap();
        assert!(
            text.ends_with(&format!(
                "; Gazette points at commit {} in rad:zMirror",
                &commit[..7]
            )),
            "{text}"
        );
        let (descriptor, bytes) = accept_sources(&context.output).unwrap().remove(0);
        assert_eq!(
            descriptor.pointer,
            Some(Pointer::File {
                repository: "rad:zMirror".into(),
                commit,
                path: "docs/guide.md".into()
            })
        );
        assert_eq!(descriptor.revision, None);
        assert_eq!(bytes, b"text\n");
        drop(dir);
    }

    #[test]
    fn a_file_pointers_address_must_name_its_commit() {
        let (dir, context, commit, checkout) = context_with_mirror_checkout("docs/guide.md");
        let problems = record_at(
            &context,
            checkout.join("docs/guide.md").to_str().unwrap(),
            "https://explorer.invalid/nodes/seed/rad:zMirror/tree/main/docs/guide.md",
        )
        .unwrap_err();
        assert_eq!(
            problems,
            [format!(
                "the public_url must open the file at commit {commit}, as the explorer's page for that commit does, so a reader sees what the reporter saw"
            )]
        );
        assert!(!context.output.join("sources").exists());
        drop(dir);
    }

    #[test]
    fn a_patch_named_by_the_role_is_resolved_and_recorded() {
        let (dir, context, root, tip) = context_with_cob("xyz.radicle.patch");
        fs::write(context.output.join("patch.json"), b"{}").unwrap();
        let object = RecordedObject::Patch {
            repository: "rad:zMirror".into(),
            patch: root.clone(),
            revision: tip.clone(),
        };
        let mut args = source_args(
            "patch.json",
            &format!("https://explorer.invalid/patches/{root}/{tip}"),
        );
        args.object = Some(object.clone());
        let text = record_source(&context, args.clone()).unwrap();
        assert!(
            text.ends_with(&format!(
                "; Gazette points at revision {} in rad:zMirror",
                &tip[..7]
            )),
            "{text}"
        );
        assert_eq!(
            accept_sources(&context.output).unwrap()[0].0.pointer,
            Some(Pointer::from(object))
        );
        args.object = Some(RecordedObject::Patch {
            repository: "rad:zMirror".into(),
            patch: root.clone(),
            revision: "f".repeat(40),
        });
        let problems = record_source(&context, args).unwrap_err();
        assert!(
            problems[0].starts_with("revision fffffff is not an operation of patch"),
            "{problems:?}"
        );
        drop(dir);
    }

    #[test]
    fn a_patch_pointers_address_must_name_its_revision() {
        let (dir, context, root, tip) = context_with_cob("xyz.radicle.patch");
        fs::write(context.output.join("patch.json"), b"{}").unwrap();
        let mut args = source_args(
            "patch.json",
            &format!("https://explorer.invalid/patches/{root}"),
        );
        args.object = Some(RecordedObject::Patch {
            repository: "rad:zMirror".into(),
            patch: root,
            revision: tip.clone(),
        });
        let problems = record_source(&context, args).unwrap_err();
        assert_eq!(
            problems,
            [format!(
                "the public_url must open the patch at revision {tip}, as the explorer's page for that revision does, so a reader sees what the reporter saw"
            )]
        );
        assert!(!context.output.join("sources").exists());
        drop(dir);
    }

    #[test]
    fn an_issue_named_by_the_role_is_resolved_and_recorded() {
        let (dir, context, root, tip) = context_with_cob("xyz.radicle.issue");
        fs::write(context.output.join("issue.json"), b"{}").unwrap();
        let mut args = source_args(
            "issue.json",
            &format!("https://explorer.invalid/issues/{root}"),
        );
        args.object = Some(RecordedObject::Issue {
            repository: "rad:zMirror".into(),
            issue: root.clone(),
            operation: tip.clone(),
        });
        let text = record_source(&context, args.clone()).unwrap();
        assert!(
            text.ends_with(&format!(
                "; Gazette points at operation {} in rad:zMirror",
                &tip[..7]
            )),
            "{text}"
        );
        let descriptor = &accept_sources(&context.output).unwrap()[0].0;
        assert_eq!(
            descriptor.pointer,
            Some(Pointer::Issue {
                repository: "rad:zMirror".into(),
                issue: root.clone(),
                operation: tip
            })
        );
        assert_eq!(descriptor.revision, None);
        let mut elsewhere = args.clone();
        elsewhere.public_url = "https://explorer.invalid/issues".into();
        assert_eq!(
            record_source(&context, elsewhere).unwrap_err(),
            [format!(
                "the public_url must open issue {root}, as the explorer's page for that issue does, so a reader sees what the reporter saw"
            )]
        );
        args.object = Some(RecordedObject::Issue {
            repository: "rad:zMirror".into(),
            issue: root,
            operation: "f".repeat(40),
        });
        let problems = record_source(&context, args).unwrap_err();
        assert!(
            problems[0].starts_with("operation fffffff is not an operation of issue"),
            "{problems:?}"
        );
        drop(dir);
    }

    #[test]
    fn an_object_is_validated_before_it_is_resolved() {
        let (dir, context) = context(ShiftKind::Report);
        fs::write(context.output.join("issue.json"), b"{}").unwrap();
        let mut args = source_args(
            "issue.json",
            &format!("https://explorer.invalid/issues/{}", "a".repeat(40)),
        );
        args.object = Some(RecordedObject::Issue {
            repository: "../outside".into(),
            issue: "a".repeat(40),
            operation: "b".repeat(40),
        });
        assert_eq!(
            record_source(&context, args.clone()).unwrap_err(),
            ["the pointer's repository must be rad: followed by base58 characters"]
        );
        args.object = Some(RecordedObject::Issue {
            repository: "rad:zMirror".into(),
            issue: "a".repeat(40),
            operation: "short".into(),
        });
        assert_eq!(
            record_source(&context, args.clone()).unwrap_err(),
            ["the pointer's operation must be 40 lowercase hex characters"]
        );
        args.object = Some(RecordedObject::Issue {
            repository: "rad:zMirror".into(),
            issue: "a".repeat(40),
            operation: "b".repeat(40),
        });
        assert_eq!(
            record_source(&context, args).unwrap_err(),
            ["the newsroom has no mirror sources/rad:zMirror"]
        );
        assert!(!context.output.join("sources").exists());
        drop(dir);
    }

    #[test]
    fn a_derived_file_pointer_must_resolve_in_the_mirror() {
        let (dir, context, commit, checkout) = context_with_mirror_checkout("docs/guide.md");
        fs::remove_dir_all(context.newsroom.join("sources/rad:zMirror/objects")).unwrap();
        let url = format!("https://explorer.invalid/tree/{commit}/docs/guide.md");
        let problems = record_at(
            &context,
            checkout.join("docs/guide.md").to_str().unwrap(),
            &url,
        )
        .unwrap_err();
        assert_eq!(
            problems,
            [format!(
                "commit {} in sources/rad:zMirror holds no docs/guide.md",
                &commit[..7]
            )]
        );
        assert!(!context.output.join("sources").exists());
        drop(dir);
    }

    #[test]
    fn a_named_object_takes_precedence_over_the_checkout_file() {
        let (dir, context, _, checkout) = context_with_mirror_checkout("docs/guide.md");
        let mut args = source_args(
            checkout.join("docs/guide.md").to_str().unwrap(),
            &format!("https://explorer.invalid/issues/{}", "a".repeat(40)),
        );
        args.object = Some(RecordedObject::Issue {
            repository: "rad:zMissing".into(),
            issue: "a".repeat(40),
            operation: "b".repeat(40),
        });
        assert_eq!(
            record_source(&context, args).unwrap_err(),
            ["the newsroom has no mirror sources/rad:zMissing"]
        );
        drop(dir);
    }

    #[test]
    fn a_file_in_a_checkout_of_no_mirror_stays_a_capture() {
        let (dir, context) = context(ShiftKind::Report);
        let (plain, checkout) = clone_plain_repository();
        let text = record(&context, checkout.join("README.md").to_str().unwrap()).unwrap();
        assert!(
            text.starts_with("recorded A record as sources/files--README.md.json"),
            "{text}"
        );
        assert_eq!(
            fs::read(context.output.join("sources/files/README.md")).unwrap(),
            b"text\n"
        );
        let descriptor = descriptor(&context, "files--README.md.json");
        assert_eq!(descriptor.file, "sources/files/README.md");
        assert_eq!((descriptor.pointer, descriptor.revision), (None, None));
        assert_eq!(accept_sources(&context.output).unwrap().len(), 1);
        drop((dir, plain));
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
    fn the_answer_says_a_stray_json_file_at_the_top_of_sources_will_be_refused() {
        let (dir, context) = context(ShiftKind::Report);
        fs::create_dir_all(context.output.join("sources")).unwrap();
        fs::write(context.output.join("sources/a.txt"), b"a").unwrap();
        fs::write(context.output.join("sources/stray.json"), b"{}").unwrap();
        let text = record(&context, "sources/a.txt").unwrap();
        assert!(!text.contains("no descriptor yet"), "{text}");
        assert!(
            text.ends_with(
                "sources/stray.json is not a source descriptor, so acceptance will refuse it; record it with record_source to move it under sources/files/, or remove it"
            ),
            "{text}"
        );
        drop(dir);
    }

    #[test]
    fn the_answer_says_a_symlinked_json_file_at_the_top_of_sources_is_passed_over() {
        let (dir, context) = context(ShiftKind::Report);
        fs::create_dir_all(context.output.join("sources")).unwrap();
        fs::write(context.output.join("sources/a.txt"), b"a").unwrap();
        fs::write(dir.path().join("elsewhere.json"), b"{}").unwrap();
        std::os::unix::fs::symlink(
            dir.path().join("elsewhere.json"),
            context.output.join("sources/linked.json"),
        )
        .unwrap();
        let text = record(&context, "sources/a.txt").unwrap();
        assert!(
            text.ends_with(
                "sources/linked.json is a symbolic link, which acceptance passes over; remove it, and record the file it points to with record_source if it is a source"
            ),
            "{text}"
        );
        assert_eq!(accept_sources(&context.output).unwrap().len(), 1);
        drop(dir);
    }

    #[test]
    fn a_symlink_planted_where_the_copy_goes_is_never_written_through() {
        let (dir, context) = context(ShiftKind::Report);
        fs::create_dir_all(context.output.join("sources/files")).unwrap();
        let target = dir.path().join("elsewhere.txt");
        std::os::unix::fs::symlink(&target, context.output.join("sources/files/x.txt")).unwrap();
        fs::write(dir.path().join("x.txt"), b"x").unwrap();
        let first = record(&context, dir.path().join("x.txt").to_str().unwrap()).unwrap();
        assert!(!target.exists());
        assert_eq!(contents(&context)[0].1, b"x");
        // A symlink inside sources/ to a file elsewhere is recorded as a
        // regular copy, which acceptance reads; the same original recorded
        // for the same address keeps its copy and descriptor.
        std::os::unix::fs::symlink(
            dir.path().join("x.txt"),
            context.output.join("sources/linked.txt"),
        )
        .unwrap();
        let text = record(&context, "sources/linked.txt").unwrap();
        assert_eq!(text.lines().next(), first.lines().next());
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
        assert_eq!(
            descriptor(&context, "files--README.md.json").file,
            "sources/files/README.md"
        );
        let retained = contents(&context);
        assert_eq!(retained.len(), 2, "{retained:?}");
        let (second, bytes) = &retained[1];
        assert_eq!(bytes, b"second");
        assert!(
            second.starts_with("sources/files/README-") && second.ends_with(".md"),
            "{second}"
        );
        drop(dir);
    }

    /// Each accepted source's file and bytes, ordered by the bytes.
    fn contents(context: &ToolContext) -> Vec<(String, Vec<u8>)> {
        let mut retained: Vec<(String, Vec<u8>)> = accept_sources(&context.output)
            .unwrap()
            .into_iter()
            .map(|(descriptor, bytes)| (descriptor.file, bytes))
            .collect();
        retained.sort_by(|a, b| a.1.cmp(&b.1));
        retained
    }

    fn record_at(context: &ToolContext, file: &str, url: &str) -> Result<String, Problems> {
        record_source(
            context,
            RecordSource {
                public_url: url.into(),
                description: format!("The page at {url}"),
                file: file.into(),
                object: None,
            },
        )
    }

    #[test]
    fn a_scratch_file_recorded_again_for_another_address_keeps_both_sources() {
        let (dir, context) = context(ShiftKind::Report);
        let page = dir.path().join("page.html");
        let page = page.to_str().unwrap();
        fs::write(page, b"first page").unwrap();
        record_at(&context, page, "https://example.org/one").unwrap();
        fs::write(page, b"second page").unwrap();
        let text = record_at(&context, page, "https://example.org/two").unwrap();
        assert!(
            text.starts_with(
                "recorded The page at https://example.org/two as sources/files--page-"
            ),
            "{text}"
        );
        let sources = accept_sources(&context.output).unwrap();
        assert_eq!(sources.len(), 2);
        for (descriptor, bytes) in sources {
            let expected: &[u8] = if descriptor.public_url.ends_with("one") {
                b"first page"
            } else {
                b"second page"
            };
            assert_eq!(bytes, expected, "{}", descriptor.public_url);
        }
        // The same address again replaces its own copy and descriptor.
        fs::write(page, b"first page, later").unwrap();
        record_at(&context, page, "https://example.org/one").unwrap();
        let retained = contents(&context);
        assert_eq!(retained.len(), 2);
        assert_eq!(retained[0].1, b"first page, later");
        drop(dir);
    }

    #[test]
    fn a_file_kept_in_place_recorded_for_another_address_names_the_replaced_record() {
        let (dir, context) = context(ShiftKind::Report);
        fs::create_dir_all(context.output.join("sources")).unwrap();
        fs::write(context.output.join("sources/page.html"), b"one").unwrap();
        record_at(&context, "sources/page.html", "https://example.org/one").unwrap();
        fs::write(context.output.join("sources/page.html"), b"two").unwrap();
        let text = record_at(&context, "sources/page.html", "https://example.org/two").unwrap();
        assert!(
            text.contains("sources/page.html.json described https://example.org/one, which is no longer recorded"),
            "{text}"
        );
        assert_eq!(accept_sources(&context.output).unwrap().len(), 1);
        drop(dir);
    }

    #[test]
    fn descriptor_names_never_collide() {
        let (dir, context) = context(ShiftKind::Report);
        fs::create_dir_all(context.output.join("sources/a")).unwrap();
        fs::write(context.output.join("sources/a/b.txt"), b"nested").unwrap();
        fs::write(context.output.join("sources/a--b.txt"), b"flat").unwrap();
        record(&context, "sources/a/b.txt").unwrap();
        record(&context, "sources/a--b.txt").unwrap();
        fs::write(context.output.join("sources/files--x.txt"), b"top").unwrap();
        record(&context, "sources/files--x.txt").unwrap();
        fs::write(dir.path().join("x.txt"), b"copied").unwrap();
        record(&context, dir.path().join("x.txt").to_str().unwrap()).unwrap();
        let retained = contents(&context);
        let bytes: Vec<&[u8]> = retained.iter().map(|(_, bytes)| bytes.as_slice()).collect();
        assert_eq!(bytes, [b"copied".as_slice(), b"flat", b"nested", b"top"]);
        drop(dir);
    }

    #[test]
    fn a_copy_never_overwrites_a_file_the_role_put_under_sources_files() {
        let (dir, context) = context(ShiftKind::Report);
        fs::create_dir_all(context.output.join("sources/files")).unwrap();
        fs::write(context.output.join("sources/files/x.txt"), b"the role's").unwrap();
        fs::write(dir.path().join("x.txt"), b"copied").unwrap();
        record(&context, dir.path().join("x.txt").to_str().unwrap()).unwrap();
        assert_eq!(
            fs::read(context.output.join("sources/files/x.txt")).unwrap(),
            b"the role's"
        );
        record(&context, "sources/files/x.txt").unwrap();
        let retained = contents(&context);
        let bytes: Vec<&[u8]> = retained.iter().map(|(_, bytes)| bytes.as_slice()).collect();
        assert_eq!(bytes, [b"copied".as_slice(), b"the role's"]);
        drop(dir);
    }

    #[test]
    fn a_png_is_checked_by_the_file_it_resolves_to() {
        let (dir, context) = context(ShiftKind::Report);
        fs::create_dir_all(context.output.join("sources")).unwrap();
        fs::write(dir.path().join("img.png"), b"not a png").unwrap();
        std::os::unix::fs::symlink(
            dir.path().join("img.png"),
            context.output.join("sources/link.txt"),
        )
        .unwrap();
        let problems = record(&context, "sources/link.txt").unwrap_err();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with("sources/link.txt: "),
            "{problems:?}"
        );
        assert!(!context.output.join("sources/files/img.png").exists());
        drop(dir);
    }

    #[test]
    fn a_png_sharing_a_basename_keeps_its_extension() {
        let (dir, context) = context(ShiftKind::Report);
        for sub in ["one", "two"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
            fs::write(
                dir.path().join(sub).join("chart.png"),
                gazette_fakes::ONE_PIXEL_PNG,
            )
            .unwrap();
            record(
                &context,
                dir.path().join(sub).join("chart.png").to_str().unwrap(),
            )
            .unwrap();
        }
        let retained = contents(&context);
        assert_eq!(retained.len(), 2);
        assert!(
            retained.iter().all(|(file, _)| file.ends_with(".png")),
            "{retained:?}"
        );
        drop(dir);
    }

    #[test]
    fn a_symlinked_directory_under_sources_is_neither_walked_nor_written_through() {
        let (dir, context) = context(ShiftKind::Report);
        let elsewhere = dir.path().join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::write(elsewhere.join("far.txt"), b"far").unwrap();
        fs::create_dir_all(context.output.join("sources")).unwrap();
        std::os::unix::fs::symlink(&elsewhere, context.output.join("sources/away")).unwrap();
        fs::write(context.output.join("sources/a.txt"), b"a").unwrap();
        let text = record(&context, "sources/a.txt").unwrap();
        assert!(!text.contains("far.txt"), "{text}");
        std::os::unix::fs::symlink(&elsewhere, context.output.join("sources/files")).unwrap();
        fs::write(dir.path().join("x.txt"), b"x").unwrap();
        let problems = record(&context, dir.path().join("x.txt").to_str().unwrap()).unwrap_err();
        assert!(problems[0].contains("symbolic link"), "{problems:?}");
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 1);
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
                    object: None,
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
                object: None,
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
    fn a_changed_or_untracked_file_in_a_mirror_checkout_stays_a_capture() {
        let (dir, context, _, checkout) = context_with_mirror_checkout("docs/guide.md");
        fs::write(checkout.join("docs/guide.md"), b"changed").unwrap();
        fs::write(checkout.join("untracked.md"), b"untracked").unwrap();
        for name in ["docs/guide.md", "untracked.md"] {
            record(&context, checkout.join(name).to_str().unwrap()).unwrap();
        }
        let sources = accept_sources(&context.output).unwrap();
        assert_eq!(sources.len(), 2);
        for (descriptor, _) in sources {
            assert_eq!((descriptor.pointer, descriptor.revision), (None, None));
        }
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
                object: None,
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
