//! "click search"
//! "Type `Perf Agent`"
//! "[ENTER]"
//! "the page is opened"
//!
//! 「[Opus 5.5] The pane, whole: the vault's names, what was typed, which row is」
//! 「[Opus 5.5] chosen, and what Enter, a click and the arrows do. The shim sends what」
//! 「[Opus 5.5] happened and draws what comes back.」

use std::cell::RefCell;

use sacred_error::{Error, Origin, Severity, What};
use serde::{Deserialize, Serialize};

// "and names, it could rank agent names higher"
// "so you can easily get to specific Agent governance without knowing the name of the governing document"
// "if fia is find in agent"
// "then names is find an agent"
/// 「[Opus 5.5] Where an agent's governance stands in the vault: a doc there names an」
/// 「[Opus 5.5] agent, by its own name, with or without " Agent" after it.」
pub const AGENTS: &str = "AgentInstructions";

/// 「[Opus 5.5] How many rows the pane draws.」
pub const SHOWN: usize = 60;

fn no_clock() -> String {
    String::new()
}

static NAMES: Origin = Origin::new("names", no_clock);

/// 「[Opus 5.5] One file of the vault, as the shim reads it.」
#[derive(Clone, Debug, Deserialize)]
pub struct File {
    pub path: String,
    #[serde(default)]
    pub mtime: f64,
}

/// 「[Opus 5.5] What happened in the pane.」
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Files(Vec<File>),
    Typed(String),
    Key {
        key: String,
        #[serde(default)]
        meta: bool,
    },
    Clicked {
        row: usize,
        #[serde(default)]
        meta: bool,
    },
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    pub name: String,
    pub folder: String,
    pub active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Open {
    pub path: String,
    pub new_tab: bool,
}

/// 「[Opus 5.5] The pane as it is now, what to open, and the Error when something broke.」
#[derive(Debug, Serialize)]
pub struct Answer {
    pub typed: String,
    pub rows: Vec<Row>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<Open>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Error>,
}

struct Entry {
    path: String,
    name: String,
    folder: String,
    name_lower: String,
    path_lower: String,
    mtime: f64,
    agent: Option<String>,
    agent_lower: String,
}

impl Entry {
    fn of(file: File) -> Self {
        let (folder, file_name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
        let name = file_name
            .strip_suffix(".md")
            .unwrap_or(file_name)
            .to_string();
        let governs = folder == AGENTS || folder.ends_with(&format!("/{AGENTS}"));
        let agent = governs.then(|| name.strip_suffix(" Agent").unwrap_or(&name).to_string());
        Self {
            agent_lower: agent.as_deref().unwrap_or_default().to_lowercase(),
            agent,
            name_lower: name.to_lowercase(),
            path_lower: file.path.to_lowercase(),
            folder: folder.to_string(),
            name,
            path: file.path.clone(),
            mtime: file.mtime,
        }
    }
}

#[derive(Default)]
pub struct Pane {
    files: Vec<Entry>,
    typed: String,
    at: usize,
    shown: Vec<usize>,
}

/// 「[Opus 5.5] The span of the first places `needle` is found in `hay` in order, or」
/// 「[Opus 5.5] `None` when it is not all there.」
fn span(hay: &str, needle: &str) -> Option<usize> {
    let mut want = needle.chars().filter(|c| !c.is_whitespace()).peekable();
    want.peek()?;
    let mut first = None;
    let mut last = 0;
    for (i, c) in hay.chars().enumerate() {
        let Some(&w) = want.peek() else { break };
        if c == w {
            first.get_or_insert(i);
            last = i;
            want.next();
        }
    }
    if want.peek().is_some() {
        return None;
    }
    Some(last - first.unwrap_or(last))
}

/// 「[Opus 5.5] How a name holds what was typed: as typed, then starting with it, then」
/// 「[Opus 5.5] holding it, then holding its letters in order, with how far apart.」
fn held(name: &str, q: &str) -> Option<(u8, usize)> {
    if name == q {
        Some((0, 0))
    } else if name.starts_with(q) {
        Some((1, 0))
    } else if name.contains(q) {
        Some((2, 0))
    } else {
        span(name, q).map(|s| (3, s))
    }
}

/// 「[Opus 5.5] An agent whose name or governing doc holds what was typed comes first;」
/// 「[Opus 5.5] then every other name that holds it; then a path that holds its letters.」
/// 「[Opus 5.5] Among equals, the closer hold, the shorter name, the newer file.」
fn rank(files: &[Entry], typed: &str) -> Vec<usize> {
    let q = typed.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u8, u8, usize, usize, f64, usize)> = Vec::new();
    for (i, f) in files.iter().enumerate() {
        let by_agent = f.agent.as_ref().and_then(|_| held(&f.agent_lower, &q));
        let by_name = held(&f.name_lower, &q);
        let best = match (by_agent, by_name) {
            (Some(a), Some(n)) => Some(a.min(n)),
            (a, n) => a.or(n),
        };
        let (group, (tier, tight)) = match best {
            Some(hold) if f.agent.is_some() => (0, hold),
            Some(hold) => (1, hold),
            None => match span(&f.path_lower, &q) {
                Some(s) => (2, (4, s)),
                None => continue,
            },
        };
        found.push((group, tier, tight, f.name.chars().count(), f.mtime, i));
    }
    found.sort_by(|a, b| {
        (a.0, a.1, a.2, a.3)
            .cmp(&(b.0, b.1, b.2, b.3))
            .then_with(|| b.4.total_cmp(&a.4))
    });
    found.into_iter().take(SHOWN).map(|f| f.5).collect()
}

impl Pane {
    fn shown_path(&self, row: usize) -> Option<String> {
        let i = *self.shown.get(row)?;
        self.files.get(i).map(|f| f.path.clone())
    }

    fn answer(&self, open: Option<Open>, error: Option<Error>) -> Answer {
        let rows = self
            .shown
            .iter()
            .enumerate()
            .filter_map(|(row, &i)| {
                self.files.get(i).map(|f| Row {
                    name: f.name.clone(),
                    folder: f.folder.clone(),
                    active: row == self.at,
                    agent: f.agent.clone(),
                })
            })
            .collect();
        Answer {
            typed: self.typed.clone(),
            rows,
            open,
            error,
        }
    }

    fn again(&mut self) {
        self.shown = rank(&self.files, &self.typed);
        self.at = self.at.min(self.shown.len().saturating_sub(1));
    }

    pub fn step(&mut self, event: Event) -> Answer {
        match event {
            Event::Files(files) => {
                self.files = files.into_iter().map(Entry::of).collect();
                self.again();
            }
            Event::Typed(typed) => {
                self.typed = typed;
                self.at = 0;
                self.again();
            }
            Event::Key { key, meta } => match key.as_str() {
                "Enter" => {
                    let open = self.shown_path(self.at).map(|path| Open {
                        path,
                        new_tab: meta,
                    });
                    return self.answer(open, None);
                }
                "ArrowDown" => {
                    self.at = (self.at + 1).min(self.shown.len().saturating_sub(1));
                }
                "ArrowUp" => self.at = self.at.saturating_sub(1),
                "Escape" => {
                    self.typed.clear();
                    self.at = 0;
                    self.again();
                }
                other => {
                    let what = What::new(
                        Severity::Warn,
                        "names",
                        "the pane was sent a key it does not answer",
                        format!("{other:?} is not Enter, ArrowDown, ArrowUp or Escape"),
                    );
                    return self.answer(None, Some(NAMES.make(what)));
                }
            },
            Event::Clicked { row, meta } => {
                let Some(path) = self.shown_path(row) else {
                    let what = What::new(
                        Severity::Warn,
                        "names",
                        "a row that is not shown was clicked",
                        format!("row {row} of {} shown", self.shown.len()),
                    );
                    return self.answer(None, Some(NAMES.make(what)));
                };
                self.at = row;
                return self.answer(
                    Some(Open {
                        path,
                        new_tab: meta,
                    }),
                    None,
                );
            }
        }
        self.answer(None, None)
    }
}

thread_local! {
    static PANE: RefCell<Pane> = RefCell::new(Pane::default());
}

/// 「[Opus 5.5] The pane's answer to what the shim sent, as JSON. What the pane cannot」
/// 「[Opus 5.5] read is an Error of `names`, with what was sent kept whole as its raw.」
#[must_use]
pub fn step_bytes(bytes: &[u8]) -> String {
    let answer = PANE.with(|pane| {
        let mut pane = pane.borrow_mut();
        let failed = |why: String| {
            let mut what = What::new(
                Severity::Error,
                "names",
                "the pane did not understand what happened",
                why,
            );
            what.raw = Some(String::from_utf8_lossy(bytes).into_owned());
            NAMES.make(what)
        };
        match std::str::from_utf8(bytes) {
            Err(e) => pane.answer(None, Some(failed(e.to_string()))),
            Ok(text) => match serde_json::from_str::<Event>(text) {
                Ok(event) => pane.step(event),
                Err(e) => pane.answer(None, Some(failed(e.to_string()))),
            },
        }
    });
    match serde_json::to_string(&answer) {
        Ok(json) => json,
        Err(e) => format!(
            r#"{{"failed":{}}}"#,
            serde_json::Value::String(e.to_string())
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn vault() -> Pane {
        let mut pane = Pane::default();
        let files = [
            ("QNTX/AgentInstructions/Fuck Agent.md", 3.0),
            ("QNTX/AgentInstructions/Perf Agent.md", 1.0),
            ("QNTX/ADR/ADR-048-Node-Agent.md", 2.0),
            ("Days/2026-11-04.md", 4.0),
            ("Perf Agent notes.md", 5.0),
            ("perf.canvas", 6.0),
        ]
        .map(|(path, mtime)| File {
            path: path.into(),
            mtime,
        });
        pane.step(Event::Files(files.to_vec()));
        pane
    }

    fn names(answer: &Answer) -> Vec<&str> {
        answer.rows.iter().map(|r| r.name.as_str()).collect()
    }

    #[test]
    fn the_name_as_typed_is_first_and_enter_opens_it() {
        let mut pane = vault();
        let shown = pane.step(Event::Typed("Perf Agent".into()));
        assert_eq!(names(&shown), vec!["Perf Agent", "Perf Agent notes"]);
        assert_eq!(shown.rows[0].folder, "QNTX/AgentInstructions");
        assert!(shown.rows[0].active);
        let opened = pane.step(Event::Key {
            key: "Enter".into(),
            meta: false,
        });
        assert_eq!(
            opened.open,
            Some(Open {
                path: "QNTX/AgentInstructions/Perf Agent.md".into(),
                new_tab: false
            })
        );
    }

    #[test]
    fn the_arrows_choose_and_enter_opens_the_chosen() {
        let mut pane = vault();
        pane.step(Event::Typed("perf".into()));
        let down = |pane: &mut Pane| {
            pane.step(Event::Key {
                key: "ArrowDown".into(),
                meta: false,
            })
        };
        down(&mut pane);
        let last = (0..10).map(|_| down(&mut pane)).last().unwrap();
        let chosen = last.rows.iter().position(|r| r.active).unwrap();
        assert_eq!(chosen, last.rows.len() - 1, "the arrow went past the rows");
        let up = pane.step(Event::Key {
            key: "ArrowUp".into(),
            meta: false,
        });
        assert!(up.rows[chosen - 1].active);
        let opened = pane.step(Event::Key {
            key: "Enter".into(),
            meta: true,
        });
        assert!(opened.open.unwrap().new_tab);
    }

    // "so you can easily get to specific Agent governance without knowing the name of the governing document"
    #[test]
    fn an_agent_is_found_by_its_name_before_any_other_note() {
        let mut pane = vault();
        let shown = pane.step(Event::Typed("perf".into()));
        assert_eq!(
            names(&shown),
            vec!["Perf Agent", "perf.canvas", "Perf Agent notes"]
        );
        assert_eq!(shown.rows[0].agent.as_deref(), Some("Perf"));
        assert_eq!(shown.rows[1].agent, None);
        assert_eq!(
            names(&pane.step(Event::Typed("fuck".into()))),
            vec!["Fuck Agent"]
        );
    }

    #[test]
    fn agents_come_first_and_then_what_starts_with_it_before_what_holds_it() {
        let mut pane = vault();
        assert_eq!(
            names(&pane.step(Event::Typed("agent".into()))),
            vec![
                "Fuck Agent",
                "Perf Agent",
                "Perf Agent notes",
                "ADR-048-Node-Agent"
            ]
        );
        assert_eq!(
            names(&pane.step(Event::Typed("2026".into()))),
            vec!["2026-11-04"]
        );
    }

    #[test]
    fn letters_in_order_find_a_name_and_then_a_path() {
        let mut pane = vault();
        assert_eq!(
            names(&pane.step(Event::Typed("pfag".into()))),
            vec!["Perf Agent", "Perf Agent notes"]
        );
        assert_eq!(
            names(&pane.step(Event::Typed("days 11".into()))),
            vec!["2026-11-04"]
        );
    }

    #[test]
    fn escape_and_nothing_typed_show_nothing() {
        let mut pane = vault();
        pane.step(Event::Typed("perf".into()));
        let cleared = pane.step(Event::Key {
            key: "Escape".into(),
            meta: false,
        });
        assert_eq!(cleared.typed, "");
        assert!(cleared.rows.is_empty());
        let nothing = pane.step(Event::Key {
            key: "Enter".into(),
            meta: false,
        });
        assert!(nothing.open.is_none());
    }

    #[test]
    fn a_click_opens_its_row() {
        let mut pane = vault();
        pane.step(Event::Typed("agent".into()));
        let opened = pane.step(Event::Clicked {
            row: 1,
            meta: false,
        });
        assert_eq!(
            opened.open.unwrap().path,
            "QNTX/AgentInstructions/Perf Agent.md"
        );
        let missed = pane.step(Event::Clicked {
            row: 40,
            meta: false,
        });
        assert_eq!(
            missed.error.unwrap().title(),
            "a row that is not shown was clicked"
        );
    }

    #[test]
    fn what_cannot_be_read_is_an_error_of_names_with_it_kept_whole() {
        let sent = r#"{"pressed":"Enter"}"#;
        let answer: Value = serde_json::from_str(&step_bytes(sent.as_bytes())).unwrap();
        let error = &answer["error"];
        assert_eq!(error["title"], "the pane did not understand what happened");
        assert_eq!(error["source"], "names");
        assert_eq!(error["raw"], sent);
        assert_eq!(error["severity"], "error");
        assert_eq!(answer["rows"], json!([]));
    }

    #[test]
    fn the_wire_reads_as_the_shim_writes_it() {
        let files = json!({"files": [{"path": "a/Perf Agent.md", "mtime": 1}]});
        let loaded: Value =
            serde_json::from_str(&step_bytes(files.to_string().as_bytes())).unwrap();
        assert!(loaded.get("error").is_none());
        let shown: Value = serde_json::from_str(&step_bytes(br#"{"typed":"perf agent"}"#)).unwrap();
        assert_eq!(
            shown["rows"],
            json!([{"name": "Perf Agent", "folder": "a", "active": true}])
        );
        let opened: Value =
            serde_json::from_str(&step_bytes(br#"{"key":{"key":"Enter","meta":false}}"#)).unwrap();
        assert_eq!(
            opened["open"],
            json!({"path": "a/Perf Agent.md", "new_tab": false})
        );
        assert!(opened.get("error").is_none());
    }
}
