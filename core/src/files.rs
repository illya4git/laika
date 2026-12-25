//! Copies of the files that the user gives the AI, in a folder that Laika owns.
//!
//! The AI runs in that folder, so it can read them and nothing else, and never
//! touches the originals.

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

use serde::Serialize;

/// The subfolder for files that belong to one question.
const ATTACHMENTS: &str = "attachments";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct File {
    /// Its name in the folder.
    pub name: String,
    /// Differs each time that a file is copied, so a newer copy can be noticed.
    pub version: u64,
    #[serde(skip)]
    source: PathBuf,
}

pub struct Files {
    folder: PathBuf,
    files: Vec<File>,
    /// Paths inside the folder.
    attachments: Vec<String>,
    copies: u64,
}

impl Files {
    /// Takes over `folder` and empties it.
    pub fn new(folder: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&folder)?;
        let mut files = Self {
            folder,
            files: Vec::new(),
            attachments: Vec::new(),
            copies: 0,
        };
        files.clear()?;
        // Made now, so that an added file can't take its name.
        fs::create_dir(files.folder.join(ATTACHMENTS))?;
        Ok(files)
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn list(&self) -> &[File] {
        &self.files
    }

    /// Copies a file into the folder. Adding the same one again updates its copy.
    pub fn add(&mut self, source: &Path) -> io::Result<()> {
        if !source.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "it isn't a file",
            ));
        }
        let known = self.files.iter().position(|f| f.source == source);
        let name = match known {
            Some(i) => self.files[i].name.clone(),
            None => free_name(&self.folder, source),
        };
        let copy = self.folder.join(&name);
        // Copying onto a read-only file would fail.
        if known.is_some() {
            remove_if_there(&copy)?;
        }
        if let Err(e) = fs::copy(source, &copy) {
            let _ = fs::remove_file(&copy);
            self.files.retain(|f| f.name != name);
            return Err(e);
        }
        self.copies += 1;
        let file = File {
            name,
            version: self.copies,
            source: source.into(),
        };
        match known {
            Some(i) => self.files[i] = file,
            None => self.files.push(file),
        }
        Ok(())
    }

    /// Only removes files that were added, whatever the name says.
    pub fn remove(&mut self, name: &str) -> io::Result<()> {
        let Some(i) = self.files.iter().position(|f| f.name == name) else {
            return Ok(());
        };
        remove_if_there(&self.folder.join(name))?;
        self.files.remove(i);
        Ok(())
    }

    /// Saves a file that belongs to a question. Returns its path inside the
    /// folder, such as `attachments/image.png`.
    pub fn attach(&mut self, name: &str, contents: &[u8]) -> io::Result<String> {
        // Only the last part, so that no name can lead out of the folder.
        let name = Path::new(name)
            .file_name()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "it has no name"))?;
        let folder = self.folder.join(ATTACHMENTS);
        fs::create_dir_all(&folder)?;
        let name = free_name(&folder, Path::new(name));
        let copy = folder.join(&name);
        if let Err(e) = fs::write(&copy, contents) {
            let _ = fs::remove_file(&copy);
            return Err(e);
        }
        let path = format!("{ATTACHMENTS}/{name}");
        self.attachments.push(path.clone());
        Ok(path)
    }

    /// Only removes files that were attached, whatever the path says.
    pub fn detach(&mut self, path: &str) -> io::Result<()> {
        let Some(i) = self.attachments.iter().position(|a| a == path) else {
            return Ok(());
        };
        remove_if_there(&self.folder.join(path))?;
        self.attachments.remove(i);
        Ok(())
    }

    /// Empties the folder, including anything that the AI left there.
    pub fn clear(&mut self) -> io::Result<()> {
        self.files.clear();
        self.attachments.clear();
        // The folder itself stays, because a program may still be running in it.
        for entry in fs::read_dir(&self.folder)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                fs::remove_dir_all(entry.path())?;
            } else {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }
}

/// `notes.txt`, or `notes (2).txt` if another file has that name.
fn free_name(folder: &Path, source: &Path) -> String {
    let text = |part: Option<&OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let name = text(source.file_name());
    let stem = text(source.file_stem());
    let extension = source
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()));
    let extension = extension.unwrap_or_default();
    let mut free = name;
    let mut number = 1;
    while folder.join(&free).exists() {
        number += 1;
        free = format!("{stem} ({number}){extension}");
    }
    free
}

fn remove_if_there(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with an originals folder next to the copies, removed at the end.
    struct Test {
        root: PathBuf,
        files: Files,
    }

    impl Test {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("laika-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let files = Files::new(root.join("copies")).unwrap();
            Self { root, files }
        }

        fn original(&self, path: &str, text: &str) -> PathBuf {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }

        fn names(&self) -> Vec<&str> {
            self.files.list().iter().map(|f| f.name.as_str()).collect()
        }

        fn copy(&self, name: &str) -> String {
            fs::read_to_string(self.files.folder().join(name)).unwrap()
        }
    }

    impl Drop for Test {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn keeps_files_with_the_same_name_apart() {
        let mut t = Test::new("same");
        for (folder, text) in [("a", "one"), ("b", "two"), ("c", "three")] {
            let file = t.original(&format!("{folder}/notes.v1.txt"), text);
            t.files.add(&file).unwrap();
        }
        assert_eq!(
            t.names(),
            ["notes.v1.txt", "notes.v1 (2).txt", "notes.v1 (3).txt"]
        );
        assert_eq!(t.copy("notes.v1 (2).txt"), "two");
    }

    #[test]
    fn adding_a_file_again_updates_its_copy() {
        let mut t = Test::new("again");
        let file = t.original("a.txt", "old");
        // The copy is read-only too, which mustn't get in the way.
        let mut permissions = fs::metadata(&file).unwrap().permissions();
        let writable = permissions.clone();
        permissions.set_readonly(true);
        fs::set_permissions(&file, permissions.clone()).unwrap();
        t.files.add(&file).unwrap();
        let before = t.files.list()[0].version;

        fs::set_permissions(&file, writable.clone()).unwrap();
        fs::write(&file, "new").unwrap();
        fs::set_permissions(&file, permissions).unwrap();
        t.files.add(&file).unwrap();
        assert_eq!(t.names(), ["a.txt"]);
        assert_eq!(t.copy("a.txt"), "new");
        assert_ne!(t.files.list()[0].version, before);

        t.files.remove("a.txt").unwrap();
        assert!(t.names().is_empty() && !t.files.folder().join("a.txt").exists());
        assert!(file.exists());
        fs::set_permissions(&file, writable).unwrap();
    }

    #[test]
    fn removes_only_what_was_added() {
        let mut t = Test::new("only");
        let file = t.original("keep.txt", "keep");
        t.files.remove("../keep.txt").unwrap();
        assert!(file.exists());
        assert!(t.files.add(&t.root.clone()).is_err());
        assert!(t.files.add(&t.root.join("missing.txt")).is_err());
        assert!(t.names().is_empty());
    }

    #[test]
    fn starts_empty_and_clears_everything() {
        let mut t = Test::new("clear");
        t.original("copies/.agents/agents/laika.md", "left over");
        t.original("copies/made by the AI.txt", "left over");
        let file = t.original("a.txt", "a");
        t.files.add(&file).unwrap();
        t.files.clear().unwrap();
        assert!(t.names().is_empty() && file.exists());
        assert_eq!(fs::read_dir(t.files.folder()).unwrap().count(), 0);

        t.original("copies/old.txt", "from last time");
        let files = Files::new(t.files.folder().into()).unwrap();
        assert!(!files.folder().join("old.txt").exists());
    }

    #[test]
    fn keeps_attachments_apart_from_added_files() {
        let mut t = Test::new("attach");
        let file = t.original("image.png", "added");
        t.files.add(&file).unwrap();
        assert_eq!(
            t.files.attach("image.png", b"one").unwrap(),
            "attachments/image.png"
        );
        let second = t.files.attach("image.png", b"two").unwrap();
        assert_eq!(second, "attachments/image (2).png");
        assert_eq!(t.names(), ["image.png"]);
        assert_eq!(t.copy("image.png"), "added");
        assert_eq!(t.copy(&second), "two");

        t.files.detach(&second).unwrap();
        assert!(!t.files.folder().join(&second).exists());
        assert_eq!(t.copy("attachments/image.png"), "one");

        // An added file can't take the folder's name.
        let file = t.original("attachments", "a file");
        t.files.add(&file).unwrap();
        assert_eq!(t.names(), ["image.png", "attachments (2)"]);
    }

    #[test]
    fn attachments_stay_in_their_folder() {
        let mut t = Test::new("inside");
        let file = t.original("a.txt", "a");
        t.files.add(&file).unwrap();
        assert_eq!(
            t.files.attach("../../a.txt", b"b").unwrap(),
            "attachments/a.txt"
        );
        assert!(t.files.attach("..", b"b").is_err());
        t.files.detach("a.txt").unwrap();
        t.files.detach("attachments/../a.txt").unwrap();
        assert_eq!(t.copy("a.txt"), "a");
        assert_eq!(fs::read_to_string(file).unwrap(), "a");
    }
}
