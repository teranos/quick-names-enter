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
// "can you just finish the work here in a way that makes sense ?"
// 「[Opus 5.5] Where an agent's governance stands is the vault's to say, by the `agents`」
// 「[Opus 5.5] event: a doc in a folder of that name names an agent, by its own name, with」
// 「[Opus 5.5] or without " Agent" after it. A vault that says none has no agents.」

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
    Agents(Option<String>),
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
    /// 「[Claude] What the pane says of the Error: its title and why, as sacred-error reads」
    /// 「[Claude] them. The shim draws this, and reads nothing of the Error itself.」
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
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
    fn of(file: &File, agents: Option<&str>) -> Self {
        let (folder, file_name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
        let name = file_name
            .strip_suffix(".md")
            .unwrap_or(file_name)
            .to_string();
        let governs = agents
            .is_some_and(|agents| folder == agents || folder.ends_with(&format!("/{agents}")));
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
    agents: Option<String>,
    read: Vec<File>,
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
        let shown = error.as_ref().map(|e| match e.why() {
            "" => e.title().to_string(),
            why => format!("{}: {why}", e.title()),
        });
        Answer {
            typed: self.typed.clone(),
            rows,
            open,
            error,
            shown,
        }
    }

    fn entries(&mut self) {
        let agents = self.agents.as_deref();
        self.files = self.read.iter().map(|f| Entry::of(f, agents)).collect();
        self.again();
    }

    fn again(&mut self) {
        self.shown = rank(&self.files, &self.typed);
        self.at = self.at.min(self.shown.len().saturating_sub(1));
    }

    pub fn step(&mut self, event: Event) -> Answer {
        match event {
            Event::Agents(agents) => {
                self.agents = agents.filter(|a| !a.trim().is_empty());
                self.entries();
            }
            Event::Files(files) => {
                self.read = files;
                self.entries();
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

    // "i say we reuse the same idea of Tim, Spike and Jenny"
    // 「[Opus 5.5] A vault made up for the tests, no one's own: its agents stand in `Crew`.」
    fn vault(agents: Option<&str>) -> Pane {
        let mut pane = Pane::default();
        pane.step(Event::Agents(agents.map(Into::into)));
        let files = [
            ("Ship/Crew/Ada Agent.md", 1.0),
            ("Ship/Crew/Bo Agent.md", 3.0),
            ("Ship/Log/Night-Watch-Agent.md", 2.0),
            ("Days/2030-01-02.md", 4.0),
            ("Ada Agent notes.md", 5.0),
            ("ada.canvas", 6.0),
        ]
        .map(|(path, mtime)| File {
            path: path.into(),
            mtime,
        });
        pane.step(Event::Files(files.to_vec()));
        pane
    }

    fn crew() -> Pane {
        vault(Some("Crew"))
    }

    fn names(answer: &Answer) -> Vec<&str> {
        answer.rows.iter().map(|r| r.name.as_str()).collect()
    }

    fn key(pane: &mut Pane, key: &str, meta: bool) -> Answer {
        pane.step(Event::Key {
            key: key.into(),
            meta,
        })
    }

    // 「[Opus 5.5] --- Tim: happy path ---」

    #[test]
    fn tim_types_a_name_and_enter_opens_it() {
        let mut pane = crew();
        let shown = pane.step(Event::Typed("Ada Agent".into()));
        assert_eq!(names(&shown), vec!["Ada Agent", "Ada Agent notes"]);
        assert_eq!(shown.rows[0].folder, "Ship/Crew");
        assert!(shown.rows[0].active);
        assert_eq!(
            key(&mut pane, "Enter", false).open,
            Some(Open {
                path: "Ship/Crew/Ada Agent.md".into(),
                new_tab: false
            })
        );
    }

    #[test]
    fn tim_finds_an_agent_by_its_name_before_any_other_note() {
        let mut pane = crew();
        let shown = pane.step(Event::Typed("ada".into()));
        assert_eq!(
            names(&shown),
            vec!["Ada Agent", "ada.canvas", "Ada Agent notes"]
        );
        assert_eq!(shown.rows[0].agent.as_deref(), Some("Ada"));
        assert_eq!(shown.rows[1].agent, None);
        assert_eq!(
            names(&pane.step(Event::Typed("bo".into()))),
            vec!["Bo Agent"]
        );
    }

    #[test]
    fn tim_clicks_a_row_and_it_opens() {
        let mut pane = crew();
        pane.step(Event::Typed("agent".into()));
        let opened = pane.step(Event::Clicked {
            row: 1,
            meta: false,
        });
        assert_eq!(opened.open.unwrap().path, "Ship/Crew/Ada Agent.md");
    }

    // 「[Opus 5.5] --- Spike: edge cases ---」

    #[test]
    fn spike_says_no_agents_folder_and_no_note_is_an_agent() {
        let mut pane = vault(None);
        let shown = pane.step(Event::Typed("ada".into()));
        assert!(shown.rows.iter().all(|r| r.agent.is_none()));
        assert_eq!(
            names(&shown),
            vec!["Ada Agent", "ada.canvas", "Ada Agent notes"]
        );
        let blank = vault(Some("  ")).step(Event::Typed("bo".into()));
        assert_eq!(blank.rows[0].agent, None);
    }

    #[test]
    fn spike_presses_escape_and_enter_on_nothing() {
        let mut pane = crew();
        pane.step(Event::Typed("ada".into()));
        let cleared = key(&mut pane, "Escape", false);
        assert_eq!(cleared.typed, "");
        assert!(cleared.rows.is_empty());
        assert!(key(&mut pane, "Enter", false).open.is_none());
    }

    #[test]
    fn spike_clicks_a_row_that_is_not_shown() {
        let mut pane = crew();
        pane.step(Event::Typed("agent".into()));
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
    fn spike_sends_what_the_pane_cannot_read() {
        let sent = r#"{"pressed":"Enter"}"#;
        let answer: Value = serde_json::from_str(&step_bytes(sent.as_bytes())).unwrap();
        let error: Error = serde_json::from_value(answer["error"].clone()).unwrap();
        assert_eq!(error.title(), "the pane did not understand what happened");
        assert_eq!(error.source(), Some("names"));
        assert_eq!(error.raw(), Some(sent));
        assert_eq!(error.severity(), Severity::Error);
        assert!(!error.why().is_empty());
        assert_eq!(
            answer["shown"],
            format!("the pane did not understand what happened: {}", error.why())
        );
        assert_eq!(answer["rows"], json!([]));
    }

    // 「[Opus 5.5] --- Jenny: complex scenarios ---」

    #[test]
    fn jenny_sees_agents_first_then_starts_then_holds() {
        let mut pane = crew();
        assert_eq!(
            names(&pane.step(Event::Typed("agent".into()))),
            vec![
                "Bo Agent",
                "Ada Agent",
                "Ada Agent notes",
                "Night-Watch-Agent"
            ]
        );
        assert_eq!(
            names(&pane.step(Event::Typed("2030".into()))),
            vec!["2030-01-02"]
        );
    }

    #[test]
    fn jenny_types_letters_in_order_and_finds_a_name_then_a_path() {
        let mut pane = crew();
        assert_eq!(
            names(&pane.step(Event::Typed("adag".into()))),
            vec!["Ada Agent", "Ada Agent notes"]
        );
        assert_eq!(
            names(&pane.step(Event::Typed("days 01".into()))),
            vec!["2030-01-02"]
        );
    }

    #[test]
    fn jenny_walks_the_rows_with_the_arrows_and_opens_in_a_new_tab() {
        let mut pane = crew();
        pane.step(Event::Typed("ada".into()));
        key(&mut pane, "ArrowDown", false);
        let last = (0..10)
            .map(|_| key(&mut pane, "ArrowDown", false))
            .last()
            .unwrap();
        let chosen = last.rows.iter().position(|r| r.active).unwrap();
        assert_eq!(chosen, last.rows.len() - 1, "the arrow went past the rows");
        let up = key(&mut pane, "ArrowUp", false);
        assert!(up.rows[chosen - 1].active);
        assert!(key(&mut pane, "Enter", true).open.unwrap().new_tab);
    }

    #[test]
    fn jenny_names_the_agents_folder_after_the_files_came_in() {
        let mut pane = vault(None);
        pane.step(Event::Typed("bo".into()));
        let named = pane.step(Event::Agents(Some("Crew".into())));
        assert_eq!(named.rows[0].agent.as_deref(), Some("Bo"));
        let unnamed = pane.step(Event::Agents(None));
        assert_eq!(unnamed.rows[0].agent, None);
    }

    #[test]
    fn jenny_speaks_the_wire_as_the_shim_writes_it() {
        let named: Value = serde_json::from_str(&step_bytes(br#"{"agents":"Crew"}"#)).unwrap();
        assert!(named.get("error").is_none());
        let files = json!({"files": [{"path": "Ship/Crew/Ada Agent.md", "mtime": 1}]});
        let loaded: Value =
            serde_json::from_str(&step_bytes(files.to_string().as_bytes())).unwrap();
        assert!(loaded.get("error").is_none());
        let shown: Value = serde_json::from_str(&step_bytes(br#"{"typed":"ada agent"}"#)).unwrap();
        assert_eq!(
            shown["rows"],
            json!([{"name": "Ada Agent", "folder": "Ship/Crew", "active": true, "agent": "Ada"}])
        );
        let opened: Value =
            serde_json::from_str(&step_bytes(br#"{"key":{"key":"Enter","meta":false}}"#)).unwrap();
        assert_eq!(
            opened["open"],
            json!({"path": "Ship/Crew/Ada Agent.md", "new_tab": false})
        );
    }
}
