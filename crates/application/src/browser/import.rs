//! Importing what other browsers hold: their bookmarks and history, the
//! bookmarks and passwords files they export.

use std::path::Path;

use domain::BrowsingHistory;

use super::Browser;
use crate::BrowserError;
use crate::ports::{BrowserImports, ImportError, ImportSource, ImportedBookmark, WebEngine};

/// What an import from another browser brought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserImport {
    /// Bookmarks added.
    pub bookmarks: usize,
    /// Visits new to the history.
    pub pages: usize,
    /// What could not be read (bookmarks or history), told after what came.
    pub errors: Vec<ImportError>,
}

impl<E: WebEngine> Browser<E> {
    /// Imports the bookmarks and history of `source`. An error only when
    /// neither could be read, or when what came could not be saved.
    pub fn import_browser(
        &mut self,
        from: &dyn BrowserImports,
        source: &ImportSource,
    ) -> Result<BrowserImport, BrowserError> {
        let mut errors = Vec::new();
        let bookmarks = match from.bookmarks(source) {
            Ok(found) => self.add_imported(&source.name, found)?,
            Err(e) => {
                errors.push(e);
                0
            }
        };
        let pages = match from.history(source, BrowsingHistory::CAPACITY) {
            Ok(visits) => self.import_history(visits)?,
            Err(e) => {
                errors.push(e);
                0
            }
        };
        if errors.len() == 2 {
            let both = errors.iter().map(ToString::to_string).collect::<Vec<_>>();
            return Err(ImportError(both.join(" ")).into());
        }
        Ok(BrowserImport {
            bookmarks,
            pages,
            errors,
        })
    }

    /// Imports the bookmarks of an exported HTML file; how many were added.
    pub fn import_bookmarks_file(
        &mut self,
        from: &dyn BrowserImports,
        file: &Path,
    ) -> Result<usize, BrowserError> {
        let found = from.bookmarks_file(file)?;
        self.add_imported(i18n::notices::html_file(), found)
    }

    /// Imports the sign-ins of an exported CSV file; how many were added.
    pub fn import_passwords_file(
        &mut self,
        from: &dyn BrowserImports,
        file: &Path,
    ) -> Result<usize, BrowserError> {
        let found = from.passwords_file(file)?;
        self.import_credentials(
            found
                .into_iter()
                .map(|l| (l.address, l.username, l.password)),
        )
    }

    /// Adds bookmarks from `from` in a folder named after it.
    fn add_imported(
        &mut self,
        from: &str,
        found: Vec<ImportedBookmark>,
    ) -> Result<usize, BrowserError> {
        self.import_bookmarks(
            &i18n::notices::imported_folder(from),
            found.into_iter().map(|b| (b.address, b.title, b.folder)),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use domain::Visit;

    use super::*;
    use crate::browser::test_support::{addr, browser};
    use crate::ports::{BrowserFamily, ImportedLogin};

    /// A browser whose bookmarks can be read, its history not (or both
    /// not, when `broken`).
    struct Other {
        broken: bool,
    }

    impl BrowserImports for Other {
        fn sources(&self) -> Vec<ImportSource> {
            Vec::new()
        }
        fn bookmarks(&self, _: &ImportSource) -> Result<Vec<ImportedBookmark>, ImportError> {
            if self.broken {
                return Err(ImportError("no bookmarks".into()));
            }
            Ok(vec![ImportedBookmark {
                address: addr("https://a.com/"),
                title: "A".into(),
                folder: "Work".into(),
            }])
        }
        fn history(&self, _: &ImportSource, _: usize) -> Result<Vec<Visit>, ImportError> {
            Err(ImportError("history locked".into()))
        }
        fn bookmarks_file(&self, _: &Path) -> Result<Vec<ImportedBookmark>, ImportError> {
            self.bookmarks(&source())
        }
        fn passwords_file(&self, _: &Path) -> Result<Vec<ImportedLogin>, ImportError> {
            Ok(vec![ImportedLogin {
                address: addr("https://a.com/login"),
                username: "me".into(),
                password: "secret".into(),
            }])
        }
    }

    fn source() -> ImportSource {
        ImportSource {
            name: "Chrome".into(),
            family: BrowserFamily::Chromium,
            profile: PathBuf::new(),
        }
    }

    #[test]
    fn what_came_and_what_could_not_be_read() {
        let mut b = browser();
        let got = b
            .import_browser(&Other { broken: false }, &source())
            .unwrap();
        assert_eq!(got.bookmarks, 1);
        assert_eq!(got.pages, 0);
        assert_eq!(got.errors, [ImportError("history locked".into())]);
        let folder = i18n::notices::imported_folder("Chrome");
        assert!(
            b.bookmarks()
                .items()
                .iter()
                .any(|m| m.folder == format!("{folder}/Work"))
        );
        // Nothing readable: an error, both reasons told.
        let e = b
            .import_browser(&Other { broken: true }, &source())
            .unwrap_err();
        assert_eq!(e.to_string(), "no bookmarks history locked");
    }

    #[test]
    fn files_of_bookmarks_and_passwords() {
        let mut b = browser();
        let from = Other { broken: false };
        assert_eq!(
            b.import_bookmarks_file(&from, Path::new("b.html")).unwrap(),
            1
        );
        assert_eq!(
            b.import_passwords_file(&from, Path::new("p.csv")).unwrap(),
            1
        );
        assert!(
            b.import_bookmarks_file(&Other { broken: true }, Path::new("b.html"))
                .is_err()
        );
    }
}
