//! Brains for the tests, written byte by byte: the format is small, and a tool
//! that writes it would be one more thing to trust. `wasm.rs` starts with a good
//! one, so that a refusal says something.

use std::path::{Path, PathBuf};

use plinth_domain::testing::{choice, values};
use plinth_domain::{MemoryUse, ParamValue, Readings, WidgetAsk, WidgetName};

/// Where a brain of the tests keeps its answer, and where it asks for the
/// question to be put.
pub const ANSWER_AT: u32 = 1024;
pub const QUESTION_AT: u32 = 32768;

/// A page of memory.
pub const PAGE: u32 = 65536;

/// The instructions the brains of the tests need.
pub mod op {
    pub const UNREACHABLE: u8 = 0x00;
    pub const BLOCK: u8 = 0x02;
    pub const LOOP: u8 = 0x03;
    pub const IF: u8 = 0x04;
    pub const END: u8 = 0x0b;
    pub const BR: u8 = 0x0c;
    pub const BR_IF: u8 = 0x0d;
    pub const RETURN: u8 = 0x0f;
    pub const DROP: u8 = 0x1a;
    pub const LOCAL_GET: u8 = 0x20;
    pub const LOCAL_SET: u8 = 0x21;
    pub const LOCAL_TEE: u8 = 0x22;
    pub const GLOBAL_GET: u8 = 0x23;
    pub const GLOBAL_SET: u8 = 0x24;
    pub const LOAD_BYTE: u8 = 0x2d;
    pub const STORE_BYTE: u8 = 0x3a;
    pub const MEMORY_GROW: u8 = 0x40;
    pub const EQ: u8 = 0x46;
    pub const NE: u8 = 0x47;
    pub const GT: u8 = 0x4a;
    pub const ADD: u8 = 0x6a;
    /// The type of a block that gives nothing.
    pub const VOID: u8 = 0x40;
}

/// An unsigned number as WebAssembly writes it.
fn unsigned(mut number: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    loop {
        let low = (number & 0x7f) as u8;
        number >>= 7;
        if number == 0 {
            bytes.push(low);
            return bytes;
        }
        bytes.push(low | 0x80);
    }
}

/// A signed number as WebAssembly writes it.
fn signed(mut number: i64) -> Vec<u8> {
    let mut bytes = Vec::new();
    loop {
        let low = (number & 0x7f) as u8;
        number >>= 7;
        if (number == 0 && low & 0x40 == 0) || (number == -1 && low & 0x40 != 0) {
            bytes.push(low);
            return bytes;
        }
        bytes.push(low | 0x80);
    }
}

/// `i32.const number`.
pub fn i32_const(number: i32) -> Vec<u8> {
    [vec![0x41], signed(number.into())].concat()
}

/// `i64.const` of a place and a length, as `handle` gives them.
pub fn place(at: u32, length: u32) -> Vec<u8> {
    let both = (u64::from(at) << 32) | u64::from(length);
    [vec![0x42], signed(both as i64)].concat()
}

/// A loop that never ends.
pub fn forever() -> Vec<u8> {
    vec![op::LOOP, op::VOID, op::BR, 0, op::END]
}

/// The bytes of `text` with their number before.
fn named(text: &[u8]) -> Vec<u8> {
    [unsigned(text.len() as u32), text.to_vec()].concat()
}

fn section(id: u8, entries: &[Vec<u8>]) -> Vec<u8> {
    if entries.is_empty() {
        return Vec::new();
    }
    let body = [unsigned(entries.len() as u32), entries.concat()].concat();
    [vec![id], named(&body)].concat()
}

/// A body: four `i32` of its own after its parameters, and `code`.
fn body(code: &[u8]) -> Vec<u8> {
    named(&[&[1, 4, 0x7f], code, &[op::END]].concat())
}

/// A module, in parts.
#[derive(Debug, Clone)]
pub struct Wasm {
    /// What it asks for: of whom, its name and its kind.
    pub imports: Vec<(&'static str, &'static str, &'static [u8])>,
    /// The pages of memory it starts with.
    pub pages: u32,
    /// The elements its table starts with, if it has one.
    pub table: Option<u32>,
    /// What runs when it starts, before anything is asked.
    pub start: Option<Vec<u8>>,
    /// `alloc(length) -> place`.
    pub alloc: Vec<u8>,
    /// `handle(place, length) -> place and length`.
    pub handle: Vec<u8>,
    /// What is in its memory from the start.
    pub data: Vec<(u32, Vec<u8>)>,
    /// The one of its three exports it does not have.
    pub without: Option<&'static str>,
    /// Bytes that do nothing, in a section of their own.
    pub padding: usize,
}

impl Wasm {
    pub const FUNCTION: &'static [u8] = &[0, 2];
    pub const TABLE: &'static [u8] = &[1, 0x70, 0, 1];
    pub const MEMORY: &'static [u8] = &[2, 0, 1];
    pub const GLOBAL: &'static [u8] = &[3, 0x7f, 0];

    /// A brain that answers `answer` to everything.
    pub fn says(answer: impl AsRef<[u8]>) -> Self {
        let answer = answer.as_ref();
        Self {
            imports: Vec::new(),
            pages: 1,
            table: None,
            start: None,
            alloc: i32_const(QUESTION_AT as i32),
            handle: place(ANSWER_AT, answer.len() as u32),
            data: vec![(ANSWER_AT, answer.to_vec())],
            without: None,
            padding: 0,
        }
    }

    /// The same, doing `first` before it answers.
    pub fn after(mut self, first: &[u8]) -> Self {
        self.handle = [first, &self.handle].concat();
        self
    }

    /// A brain that answers the number `found`: 1 if `text` is anywhere in the
    /// question and 0 if it is not.
    pub fn finds(text: &str) -> Self {
        use op::*;
        const YES: &str = r#"{"level":"ok","numbers":{"found":1}}"#;
        const NO: &str = r#"{"level":"ok","numbers":{"found":0}}"#;
        const YES_AT: u32 = 2048;
        const TEXT_AT: u32 = 4096;
        // Its parameters, and how far it has got in the question and in the text.
        let [at, length, from, seen] = [0u8, 1, 2, 3];
        let size = i32_const(text.len() as i32);
        let text_at = i32_const(TEXT_AT as i32);
        let handle = [
            &[BLOCK, VOID, LOOP, VOID][..],
            // No room left for the text: it is not there.
            &[LOCAL_GET, from],
            &size,
            &[ADD, LOCAL_GET, length, GT, BR_IF, 1],
            &i32_const(0),
            &[LOCAL_SET, seen, BLOCK, VOID, LOOP, VOID],
            // All of it was the same.
            &[LOCAL_GET, seen],
            &size,
            &[EQ, IF, VOID],
            &place(YES_AT, YES.len() as u32),
            &[RETURN, END],
            &[LOCAL_GET, at, LOCAL_GET, from, ADD, LOCAL_GET, seen, ADD],
            &[LOAD_BYTE, 0, 0],
            &text_at,
            &[LOCAL_GET, seen, ADD, LOAD_BYTE, 0, 0, NE, BR_IF, 1],
            &[LOCAL_GET, seen],
            &i32_const(1),
            &[ADD, LOCAL_SET, seen, BR, 0, END, END],
            &[LOCAL_GET, from],
            &i32_const(1),
            &[ADD, LOCAL_SET, from, BR, 0, END, END],
            &place(ANSWER_AT, NO.len() as u32),
        ]
        .concat();
        Self {
            handle,
            data: vec![
                (ANSWER_AT, NO.into()),
                (YES_AT, YES.into()),
                (TEXT_AT, text.into()),
            ],
            ..Self::says("")
        }
    }

    /// The module as the file has it.
    pub fn bytes(&self) -> Vec<u8> {
        const I32: u8 = 0x7f;
        const I64: u8 = 0x7e;
        let types = [
            vec![0x60, 1, I32, 1, I32],
            vec![0x60, 2, I32, I32, 1, I64],
            vec![0x60, 0, 0],
        ];
        let imports: Vec<Vec<u8>> = self
            .imports
            .iter()
            .map(|(from, name, kind)| {
                [
                    named(from.as_bytes()),
                    named(name.as_bytes()),
                    kind.to_vec(),
                ]
                .concat()
            })
            .collect();
        // What is asked for is counted before what it has.
        let asked = |kind: u8| self.imports.iter().filter(|one| one.2[0] == kind).count() as u32;
        let alloc = asked(0);

        let mut functions = vec![vec![0], vec![1]];
        let mut bodies = vec![body(&self.alloc), body(&self.handle)];
        if let Some(start) = &self.start {
            functions.push(vec![2]);
            bodies.push(body(start));
        }
        let table = self
            .table
            .map(|elements| [vec![0x70, 0], unsigned(elements)].concat());
        let exports: Vec<Vec<u8>> = [
            ("memory", 2, 0),
            ("alloc", 0, alloc),
            ("handle", 0, alloc + 1),
        ]
        .into_iter()
        .filter(|(name, _, _)| self.without != Some(name))
        .map(|(name, kind, index)| [named(name.as_bytes()), vec![kind], unsigned(index)].concat())
        .collect();
        let data: Vec<Vec<u8>> = self
            .data
            .iter()
            .map(|(at, bytes)| {
                [vec![0], i32_const(*at as i32), vec![op::END], named(bytes)].concat()
            })
            .collect();
        let start = match self.start {
            Some(_) => [vec![8], named(&unsigned(alloc + 2))].concat(),
            None => Vec::new(),
        };
        let padding = match self.padding {
            0 => Vec::new(),
            // A section without meaning: its name is empty.
            bytes => [vec![0], named(&vec![0; bytes])].concat(),
        };
        // One at the most: that it asks for, if it does.
        let memory: Vec<Vec<u8>> = match asked(2) {
            0 => vec![[vec![0], unsigned(self.pages)].concat()],
            _ => Vec::new(),
        };
        // A number that changes, 0 at the start.
        let global = vec![I32, 1, 0x41, 0, op::END];
        [
            b"\0asm\x01\0\0\0".to_vec(),
            section(1, &types),
            section(2, &imports),
            section(3, &functions),
            section(4, &table.into_iter().collect::<Vec<_>>()),
            section(5, &memory),
            section(6, &[global]),
            section(7, &exports),
            start,
            section(10, &bodies),
            section(11, &data),
            padding,
        ]
        .concat()
    }
}

/// 46 % of CPU and 19.5 GB in use of 31.9, which is 61 %.
pub fn the_readings() -> Readings {
    const GIB: u64 = 1024 * 1024 * 1024;
    let total_bytes = (319 * GIB).div_ceil(10);
    Readings {
        cpu: Some(46),
        memory: Some(MemoryUse {
            total_bytes,
            available_bytes: total_bytes - (195 * GIB).div_ceil(10),
        }),
    }
}

/// The CPU with what the widget comes with.
pub fn the_ask() -> WidgetAsk {
    let number = ParamValue::Number;
    WidgetAsk {
        name: WidgetName::new("performance-meter").unwrap(),
        params: values(&[("measure", choice("cpu")), ("unit", choice("percent"))]),
        settings: values(&[
            ("cpu_warn", number(70)),
            ("cpu_alarm", number(80)),
            ("memory_warn", number(85)),
            ("memory_alarm", number(95)),
        ]),
        readings: the_readings(),
    }
}

/// A card with one of each thing.
pub const CARD: &str = r#"{
  "abi": 1, "id": "performance-meter", "version": "1.2.3", "author": "Plinth",
  "name": {"en": "Performance Meter", "es": "Medidor"},
  "description": {"en": "How busy the computer is."},
  "brain": "brain.wasm",
  "reads": ["cpu", "memory"],
  "params": [
    {"id": "measure", "label": {"en": "What it measures"}, "type": "choice", "default": "cpu",
     "of": [{"id": "cpu", "label": {"en": "CPU"}}, {"id": "memory", "label": {"en": "Memory"}}]}
  ],
  "settings": [
    {"id": "cpu_warn", "label": {"en": "Warning"}, "type": "number", "min": 10, "max": 99, "default": 70,
     "unit": "percent", "below": "cpu_alarm"},
    {"id": "cpu_alarm", "label": {"en": "Alarm"}, "type": "number", "min": 11, "max": 100, "default": 80,
     "unit": "percent"},
    {"id": "samples", "label": {"en": "Samples"}, "type": "number", "min": -5, "max": 5, "default": 0},
    {"id": "sound", "label": {"en": "Blink"}, "type": "flag", "default": true}
  ],
  "looks": [
    {"id": "radar", "label": {"en": "Radar"}, "file": "looks/radar.svg", "shape": "square", "warn_key": false,
     "parts": [
       {"id": "signal", "label": {"en": "Signal"}, "on": "drawing", "type": "colour",
        "from": "color.button.icon.rest"},
       {"id": "key_alarm", "label": {"en": "Key"}, "on": "key", "type": "colour",
        "from": "color.button.background.rest", "tone": "danger"},
       {"id": "glass", "label": {"en": "Glass"}, "on": "key", "type": "image"},
       {"id": "turn", "label": {"en": "Turn"}, "on": "drawing", "type": "time", "min": 1000, "max": 20000,
        "default": 4000}
     ]},
    {"id": "bar", "label": {"en": "Bar"}, "file": "looks/radar.svg", "shape": "wide", "parts": []}
  ]
}"#;

/// A drawing with what one may have.
pub const LOOK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><style>.dot { fill: var(--w-signal) } :host([data-points="4"]) .dot { opacity: 1 }</style><defs><linearGradient id="a"/></defs><g fill="url(#a)"><circle class="dot" cx="50" cy="50" r="4"/><use href="#a"/></g></svg>"##;

/// A folder of its own for a test, deleted when it ends.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new(test: &str) -> Self {
        let name = format!("plinth-plugins-{}-{test}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Puts `performance-meter` in it.
    pub fn plugin(&self, card: &str, brain: &Wasm, look: &str) {
        let plugin = self.0.join("plugins").join("performance-meter");
        std::fs::create_dir_all(plugin.join("looks")).unwrap();
        std::fs::write(plugin.join("plugin.json"), card).unwrap();
        std::fs::write(plugin.join("brain.wasm"), brain.bytes()).unwrap();
        std::fs::write(plugin.join("looks").join("radar.svg"), look).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
