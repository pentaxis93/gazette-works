//! The newsroom-owned craft repository: five role files in Git.

use crate::doctrine;
use crate::error::{Context, Error, Result};
use crate::git::git;
use crate::roles::Role;
use std::fs;
use std::path::Path;

/// Creates the repository with one founding commit of the five role files.
pub fn seed(craft: &Path) -> Result<()> {
    git(craft, &["init", "--quiet", "-b", "main"])?;
    for role in Role::ALL {
        fs::write(
            craft.join(format!("{}.md", role.name())),
            doctrine::craft(role),
        )
        .context(|| format!("cannot write the {} craft", role.name()))?;
    }
    let files: Vec<String> = Role::ALL
        .iter()
        .map(|role| format!("{}.md", role.name()))
        .collect();
    let mut add = vec!["add", "--"];
    add.extend(files.iter().map(String::as_str));
    git(craft, &add)?;
    git(craft, &["commit", "--quiet", "-m", "Founding craft"])?;
    Ok(())
}

/// A role's craft at the repository's `HEAD`.
pub fn text(root: &Path, role: Role) -> Result<String> {
    let bytes = git(
        &root.join("craft"),
        &["show", &format!("HEAD:{}.md", role.name())],
    )?;
    String::from_utf8(bytes)
        .map_err(|_| Error::new(format!("the {} craft is not UTF-8", role.name())))
}
