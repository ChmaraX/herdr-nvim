//! The picker's rows, from what the agent's logs say and what git says.
//! Pure: every fact comes in already read.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::{Op, Touch};
use crate::extract::ScrapedPath;

/// What a row is, in the order the list shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The agent wrote a file that wasn't there.
    Created,
    /// The agent changed it, and the change is still there (or can't be
    /// checked: outside git, or git still running).
    Edited,
    /// The agent changed it, and git shows no change any more.
    Undone,
    Read,
    /// A change in git that no agent's log names.
    Git,
    /// A path on the agent's screen, for an agent with no log.
    Screen,
    /// Any other file of the repo: found by typing, not listed.
    Repo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub path: String,
    pub kind: Kind,
    /// The line it opens at.
    pub line: Option<u32>,
    /// The sub-agent that touched it.
    pub by: Option<String>,
    pub touched_unix: Option<u64>,
    /// git's `+N -M` for a changed file the agent didn't create.
    pub diff_stat: Option<(u32, u32)>,
}

impl Candidate {
    pub fn repo(path: String) -> Self {
        Self {
            path,
            kind: Kind::Repo,
            line: None,
            by: None,
            touched_unix: None,
            diff_stat: None,
        }
    }

    /// Listed when nothing is typed.
    pub fn listed(&self) -> bool {
        self.kind != Kind::Repo
    }
}

/// What git says about the repo, once it has answered.
#[derive(Default)]
pub(crate) struct Git {
    /// The repo's top: files under it are checked against git.
    pub toplevel: std::path::PathBuf,
    pub changed: HashSet<String>,
    /// Committed since the agent first touched a file: its change is there.
    pub committed: HashSet<String>,
    pub stats: HashMap<String, (u32, u32)>,
    pub files: Vec<String>,
}

pub(crate) struct Input<'a> {
    pub touches: &'a [Touch],
    /// Without a log, the paths on the agent's screen are listed.
    pub has_log: bool,
    pub screen: &'a [ScrapedPath],
    /// `None` while git still runs.
    pub git: Option<&'a Git>,
    pub exists: &'a dyn Fn(&str) -> bool,
    pub mtime: &'a dyn Fn(&str) -> Option<u64>,
}

/// One row per file, its strongest kind; newest first within a kind.
pub(crate) fn rows(input: Input) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for touch in input.touches {
        let kind = match touch.op {
            Op::Read => Kind::Read,
            Op::Edit | Op::Write => Kind::Edited,
        };
        match at.get(&touch.path) {
            Some(&i) => {
                let row = &mut out[i];
                if kind <= row.kind {
                    row.by = touch.by.clone();
                }
                row.kind = row.kind.min(kind);
                row.touched_unix = row.touched_unix.max(touch.at);
            }
            None => {
                at.insert(touch.path.clone(), out.len());
                out.push(Candidate {
                    path: touch.path.clone(),
                    // A file whose first touch wrote it is one the agent made.
                    kind: if touch.op == Op::Write {
                        Kind::Created
                    } else {
                        kind
                    },
                    line: None,
                    by: touch.by.clone(),
                    touched_unix: touch.at,
                    diff_stat: None,
                });
            }
        }
    }

    if let Some(git) = input.git {
        for row in &mut out {
            let in_repo = std::path::Path::new(&row.path).starts_with(&git.toplevel);
            let changed = git.changed.contains(&row.path);
            // A write over a file git already had: an edit, not a new file.
            if row.kind == Kind::Created && git.stats.contains_key(&row.path) {
                row.kind = Kind::Edited;
            }
            if row.kind == Kind::Edited && in_repo && !changed && !git.committed.contains(&row.path)
            {
                row.kind = Kind::Undone;
            }
            // git's `+N -M` on what changed: a file the agent only read that
            // has changed since (a shell command) shows it too.
            if matches!(row.kind, Kind::Edited | Kind::Read) && changed {
                row.diff_stat = git.stats.get(&row.path).copied().filter(|s| *s != (0, 0));
            }
        }
        let mut unclaimed: Vec<&String> = git
            .changed
            .iter()
            .filter(|path| !at.contains_key(*path))
            .collect();
        unclaimed.sort();
        for path in unclaimed {
            at.insert(path.clone(), out.len());
            out.push(Candidate {
                kind: Kind::Git,
                touched_unix: (input.mtime)(path),
                diff_stat: git.stats.get(path).copied().filter(|s| *s != (0, 0)),
                ..Candidate::repo(path.clone())
            });
        }
    }

    if !input.has_log {
        for mention in input.screen {
            match at.get(&mention.path) {
                Some(&i) => out[i].line = out[i].line.or(mention.line),
                None => {
                    at.insert(mention.path.clone(), out.len());
                    out.push(Candidate {
                        kind: Kind::Screen,
                        line: mention.line,
                        ..Candidate::repo(mention.path.clone())
                    });
                }
            }
        }
    }

    if let Some(git) = input.git {
        for path in &git.files {
            if !at.contains_key(path) {
                out.push(Candidate::repo(path.clone()));
            }
        }
    }

    out.retain(|row| (input.exists)(&row.path));
    // Stable: rows with no time keep their order, after the timed ones.
    out.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then_with(|| b.touched_unix.cmp(&a.touched_unix))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &str, op: Op, at: u64, by: Option<&str>) -> Touch {
        Touch {
            path: path.into(),
            op,
            at: Some(at),
            by: by.map(str::to_owned),
        }
    }

    fn view(rows: &[Candidate]) -> Vec<(&str, Kind, Option<&str>)> {
        rows.iter()
            .filter(|c| c.listed())
            .map(|c| (c.path.as_str(), c.kind, c.by.as_deref()))
            .collect()
    }

    /// A session as it happens: the agent reads, creates, edits and undoes;
    /// a sub-agent edits; the person edits a file in nvim; git answers.
    #[test]
    fn one_row_per_file_strongest_kind_first() {
        let touches = [
            touch("/r/read.rs", Op::Read, 1, None),
            touch("/r/lib.rs", Op::Read, 2, None),
            touch("/r/lib.rs", Op::Edit, 3, None),
            touch("/r/new.rs", Op::Write, 4, None),
            touch("/r/new.rs", Op::Edit, 5, None),
            touch("/r/undone.rs", Op::Edit, 6, None),
            touch("/r/sub.rs", Op::Read, 7, None),
            touch("/r/sub.rs", Op::Edit, 8, Some("helper")),
            touch("/home/notes.md", Op::Edit, 9, None),
            touch("/r/read.rs", Op::Read, 10, Some("helper")),
            touch("/r/gone.rs", Op::Edit, 11, None),
            touch("/r/overwritten.rs", Op::Write, 12, None),
        ];
        let git = Git {
            toplevel: "/r".into(),
            changed: [
                "/r/lib.rs",
                "/r/new.rs",
                "/r/sub.rs",
                "/r/mine.rs",
                "/r/read.rs",
                "/r/overwritten.rs",
            ]
            .map(String::from)
            .into(),
            committed: HashSet::new(),
            stats: [
                ("/r/lib.rs".to_owned(), (3, 1)),
                ("/r/mine.rs".to_owned(), (1, 0)),
                ("/r/read.rs".to_owned(), (2, 2)),
                ("/r/overwritten.rs".to_owned(), (5, 4)),
            ]
            .into(),
            files: ["/r/lib.rs", "/r/other.rs"].map(String::from).into(),
        };
        let rows = rows(Input {
            touches: &touches,
            has_log: true,
            screen: &[ScrapedPath {
                path: "/r/screen.rs".into(),
                line: Some(4),
            }],
            git: Some(&git),
            exists: &|path| path != "/r/gone.rs",
            mtime: &|_| Some(0),
        });
        assert_eq!(
            view(&rows),
            [
                ("/r/new.rs", Kind::Created, None),
                ("/r/overwritten.rs", Kind::Edited, None),
                ("/home/notes.md", Kind::Edited, None),
                ("/r/sub.rs", Kind::Edited, Some("helper")),
                ("/r/lib.rs", Kind::Edited, None),
                ("/r/undone.rs", Kind::Undone, None),
                ("/r/read.rs", Kind::Read, Some("helper")),
                ("/r/mine.rs", Kind::Git, None),
            ],
            "the screen is not read when the agent has a log; a missing file is dropped"
        );
        let lib = rows.iter().find(|c| c.path == "/r/lib.rs").unwrap();
        assert_eq!(lib.diff_stat, Some((3, 1)));
        let read = rows.iter().find(|c| c.path == "/r/read.rs").unwrap();
        assert_eq!(
            read.diff_stat,
            Some((2, 2)),
            "read, then changed by a shell command"
        );
        assert_eq!(lib.touched_unix, Some(3));
        assert!(rows.iter().any(|c| c.path == "/r/other.rs" && !c.listed()));
    }

    #[test]
    fn before_git_answers_edits_are_listed_unchecked() {
        let touches = [touch("/r/a.rs", Op::Edit, 1, None)];
        let rows = rows(Input {
            touches: &touches,
            has_log: true,
            screen: &[],
            git: None,
            exists: &|_| true,
            mtime: &|_| None,
        });
        assert_eq!(view(&rows), [("/r/a.rs", Kind::Edited, None)]);
    }

    #[test]
    fn without_a_log_the_screen_lends_git_rows_their_line() {
        let git = Git {
            toplevel: "/r".into(),
            changed: ["/r/a.rs".to_owned()].into(),
            ..Git::default()
        };
        let screen = [
            ScrapedPath {
                path: "/r/a.rs".into(),
                line: Some(2),
            },
            ScrapedPath {
                path: "/r/b.rs".into(),
                line: None,
            },
        ];
        let rows = rows(Input {
            touches: &[],
            has_log: false,
            screen: &screen,
            git: Some(&git),
            exists: &|_| true,
            mtime: &|_| None,
        });
        assert_eq!(
            rows.iter()
                .map(|c| (c.path.as_str(), c.kind, c.line))
                .collect::<Vec<_>>(),
            [
                ("/r/a.rs", Kind::Git, Some(2)),
                ("/r/b.rs", Kind::Screen, None)
            ]
        );
    }
}
