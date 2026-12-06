//! What every log reader shares: JSONL lines, a byte prefilter so only the
//! lines that can name a file are parsed, and the pairing of a tool call
//! with its result (a call counts only once its result says it worked).

use std::{borrow::Cow, collections::HashMap};

use memchr::memmem;

use super::{Op, Touch};

pub(super) fn lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.split(|b| *b == b'\n').filter(|line| !line.is_empty())
}

pub(super) fn has(line: &[u8], needle: &str) -> bool {
    memmem::find(line, needle.as_bytes()).is_some()
}

/// Tool calls waiting for their result, by call id.
#[derive(Default)]
pub(super) struct Calls {
    pending: HashMap<String, Touch>,
    pub done: Vec<Touch>,
}

impl Calls {
    pub fn call(&mut self, id: &str, path: &str, op: Op, at: Option<u64>) {
        let touch = Touch {
            path: path.to_owned(),
            op,
            at,
            by: None,
        };
        self.pending.insert(id.to_owned(), touch);
    }

    pub fn result(&mut self, id: &str, ok: bool) {
        if let Some(touch) = self.pending.remove(id) {
            if ok {
                self.done.push(touch);
            }
        }
    }
}

/// A file path argument: the agents name it `path` or `file_path`.
#[derive(serde::Deserialize, Default)]
pub(super) struct PathArgs<'a> {
    #[serde(borrow, default)]
    pub path: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    pub file_path: Option<Cow<'a, str>>,
}

impl PathArgs<'_> {
    pub fn get(&self) -> Option<&str> {
        self.path.as_deref().or(self.file_path.as_deref())
    }
}
