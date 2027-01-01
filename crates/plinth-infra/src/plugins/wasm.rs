//! The cage a brain runs in: WebAssembly with nothing from outside, a limit of
//! work and of memory, and a new one for each question.
//!
//! Nothing a brain says is taken as it is: where it puts its answer, how long it
//! is, its fields, its numbers and its names are checked here, once.

use std::collections::BTreeMap;

use plinth_application::WidgetError;
use plinth_domain::{Level, ParamValue, Values, WidgetAnswer, WidgetAsk, WidgetValue, Word};
use serde::{Deserialize, Serialize};
use wasmi::errors::{ErrorKind, FuelError, InstantiationError, MemoryError, TableError};
use wasmi::{
    CompilationMode, Config, EnforcedLimits, Engine, ExternType, FuncType, Linker, Module, Store,
    StoreLimits, StoreLimitsBuilder, TrapCode, ValType,
};

use super::plain_text;

/// The work a question may take, its start and its `alloc` with it.
pub const QUESTION_FUEL: u64 = 1_000_000;

/// The most a brain may weigh, in bytes.
pub const MAX_BRAIN: usize = 1024 * 1024;

/// The most memory a brain may have, in bytes.
const MAX_MEMORY: usize = 4 * 1024 * 1024;

/// The most elements its table may have. To make one takes no work, so nothing
/// else would stop it.
const MAX_TABLE: usize = 4096;

/// The most an answer may weigh, in bytes.
const MAX_ANSWER: usize = 8 * 1024;

/// The most numbers an answer may have, and how far each may be from zero.
const MAX_NUMBERS: usize = 16;
const MAX_NUMBER: i32 = 100_000;

/// The most letters of what a brain says that are told of why it failed.
const MAX_WHY: usize = 200;

/// Why a brain is refused before any of it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrainProblem {
    /// More than 1 MB.
    TooLarge { bytes: usize },
    /// It is not WebAssembly, or not the one Plinth takes.
    NotAModule(String),
    /// It asks for something from outside, as `env.fetch`.
    Imports(String),
    /// It lacks `memory`, `alloc` or `handle`.
    Lacks(&'static str),
}

/// A brain that can be asked.
#[derive(Debug)]
pub struct Brain {
    module: Module,
}

impl Brain {
    /// The one in `wasm`. Nothing of it runs.
    pub fn load(wasm: &[u8]) -> Result<Self, BrainProblem> {
        if wasm.len() > MAX_BRAIN {
            return Err(BrainProblem::TooLarge { bytes: wasm.len() });
        }
        let mut config = Config::default();
        config
            .consume_fuel(true)
            .wasm_multi_memory(false)
            // So that it has one table at the most.
            .wasm_reference_types(false)
            .ignore_custom_sections(true)
            // What a question takes does not depend on those before it.
            .compilation_mode(CompilationMode::Eager)
            .enforced_limits(EnforcedLimits::strict());
        // One for each brain: they share nothing.
        let engine = Engine::new(&config);
        let module = Module::new(&engine, wasm)
            .map_err(|e| BrainProblem::NotAModule(told(&e.to_string())))?;
        if let Some(asked) = module.imports().next() {
            let what = format!("{}.{}", asked.module(), asked.name());
            return Err(BrainProblem::Imports(told(&what)));
        }
        let (number, place) = (ValType::I32, ValType::I64);
        let has = |name, is: &dyn Fn(ExternType) -> bool| {
            let is_there = module.get_export(name).is_some_and(is);
            is_there.then_some(()).ok_or(BrainProblem::Lacks(name))
        };
        let is_function = |export: ExternType, takes: &[ValType], gives: ValType| {
            let wanted = FuncType::new(takes.iter().copied(), [gives]);
            export.func().is_some_and(|function| *function == wanted)
        };
        has("memory", &|export| export.memory().is_some())?;
        has("alloc", &|export| is_function(export, &[number], number))?;
        has("handle", &|export| {
            is_function(export, &[number, number], place)
        })?;
        Ok(Self { module })
    }

    /// Asks it in a cage of its own, which ends with the answer.
    pub fn ask(&self, ask: &WidgetAsk) -> Result<WidgetAnswer, WidgetError> {
        self.ask_in(&mut self.cage()?, ask)
    }

    /// Where a question is asked: its limits, and all its work to do.
    fn cage(&self) -> Result<Store<StoreLimits>, WidgetError> {
        let limits = StoreLimitsBuilder::new()
            .memory_size(MAX_MEMORY)
            .table_elements(MAX_TABLE)
            .memories(1)
            .tables(1)
            .instances(1)
            .trap_on_grow_failure(true)
            .build();
        let mut cage = Store::new(self.module.engine(), limits);
        cage.limiter(|limits| limits);
        cage.set_fuel(QUESTION_FUEL).map_err(why)?;
        Ok(cage)
    }

    fn ask_in(
        &self,
        cage: &mut Store<StoreLimits>,
        ask: &WidgetAsk,
    ) -> Result<WidgetAnswer, WidgetError> {
        let question = question_of(ask)?;
        let length = i32::try_from(question.len())
            .map_err(|_| bad("the question does not fit in a memory"))?;
        // Nothing is given to it: its `start` runs here, with the same limits.
        let nothing = Linker::new(self.module.engine());
        let brain = nothing
            .instantiate_and_start(&mut *cage, &self.module)
            .map_err(why)?;
        let memory = brain
            .get_memory(&*cage, "memory")
            .ok_or_else(|| bad("it has no memory"))?;
        let alloc = brain
            .get_typed_func::<i32, i32>(&*cage, "alloc")
            .map_err(why)?;
        let handle = brain
            .get_typed_func::<(i32, i32), i64>(&*cage, "handle")
            .map_err(why)?;

        let at = alloc.call(&mut *cage, length).map_err(why)?;
        memory
            .write(&mut *cage, place(at.cast_unsigned())?, &question)
            .map_err(|_| bad("the question does not fit where it says"))?;
        let both = handle
            .call(&mut *cage, (at, length))
            .map_err(why)?
            .cast_unsigned();
        // The place in the 32 bits above, and the length in those below.
        let (at, length) = ((both >> 32) as u32, both as u32);
        let length = place(length)?;
        if length == 0 || length > MAX_ANSWER {
            return Err(bad(&format!("an answer of {length} bytes")));
        }
        let mut answer = vec![0; length];
        memory
            .read(&*cage, place(at)?, &mut answer)
            .map_err(|_| bad("its answer is not in its memory"))?;
        answer_in(&answer)
    }
}

/// A place in a memory, or a length of it.
fn place(at: u32) -> Result<usize, WidgetError> {
    usize::try_from(at).map_err(|_| bad("a place there is not"))
}

/// An answer that is not one, and why. What a brain wrote may be in `why`, so it
/// is told short and in plain letters.
fn bad(why: &str) -> WidgetError {
    WidgetError::BadAnswer(told(why))
}

fn told(why: &str) -> String {
    plain_text(why).chars().take(MAX_WHY).collect()
}

/// What `error`, of the interpreter, says of the brain.
fn why(error: wasmi::Error) -> WidgetError {
    let crashed = || WidgetError::Crashed(told(&error.to_string()));
    let of_memory = |error: &MemoryError| match error {
        MemoryError::OutOfFuel { .. } => WidgetError::OutOfTime,
        MemoryError::ResourceLimiterDeniedAllocation | MemoryError::OutOfSystemMemory => {
            WidgetError::OutOfMemory
        }
        _ => crashed(),
    };
    let of_table = |error: &TableError| match error {
        TableError::OutOfFuel { .. } => WidgetError::OutOfTime,
        TableError::ResourceLimiterDeniedAllocation | TableError::OutOfSystemMemory => {
            WidgetError::OutOfMemory
        }
        _ => crashed(),
    };
    match error.kind() {
        ErrorKind::TrapCode(TrapCode::OutOfFuel) | ErrorKind::Fuel(FuelError::OutOfFuel { .. }) => {
            WidgetError::OutOfTime
        }
        ErrorKind::TrapCode(TrapCode::GrowthOperationLimited | TrapCode::OutOfSystemMemory) => {
            WidgetError::OutOfMemory
        }
        // As it starts, and as it goes on.
        ErrorKind::Instantiation(InstantiationError::FailedToInstantiateMemory(error))
        | ErrorKind::Memory(error) => of_memory(error),
        ErrorKind::Instantiation(InstantiationError::FailedToInstantiateTable(error))
        | ErrorKind::Table(error) => of_table(error),
        _ => crashed(),
    }
}

// --- What it is asked ---

/// A question as JSON: version 1 of what a brain and Plinth say to each other.
#[derive(Serialize)]
struct Question<'a> {
    abi: u32,
    #[serde(rename = "do")]
    what: &'static str,
    params: BTreeMap<&'a str, Told<'a>>,
    settings: BTreeMap<&'a str, Told<'a>>,
    readings: ToldReadings,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Told<'a> {
    Number(i32),
    Flag(bool),
    Choice(&'a str),
}

/// What could not be read, or the card does not say it reads, is not there.
#[derive(Serialize)]
struct ToldReadings {
    #[serde(skip_serializing_if = "Option::is_none")]
    cpu: Option<ToldCpu>,
    #[serde(skip_serializing_if = "Option::is_none")]
    memory: Option<ToldMemory>,
}

#[derive(Serialize)]
struct ToldCpu {
    percent: u8,
}

#[derive(Serialize)]
struct ToldMemory {
    percent: u8,
    /// In tenths of a GB: a brain is told no decimals.
    tenths: u32,
    total_tenths: u32,
}

fn question_of(ask: &WidgetAsk) -> Result<Vec<u8>, WidgetError> {
    fn all(values: &Values) -> BTreeMap<&str, Told<'_>> {
        let each = values.iter().map(|(name, value)| {
            let value = match value {
                ParamValue::Number(number) => Told::Number(*number),
                ParamValue::Flag(flag) => Told::Flag(*flag),
                ParamValue::Choice(word) => Told::Choice(word.as_str()),
            };
            (name.as_str(), value)
        });
        each.collect()
    }
    let readings = ToldReadings {
        cpu: ask.readings.cpu.map(|percent| ToldCpu { percent }),
        memory: ask.readings.memory.map(|memory| ToldMemory {
            percent: memory.percent(),
            tenths: memory.used_tenths_of_gb(),
            total_tenths: memory.total_tenths_of_gb(),
        }),
    };
    let question = Question {
        abi: 1,
        what: "show",
        params: all(&ask.params),
        settings: all(&ask.settings),
        readings,
    };
    serde_json::to_vec(&question).map_err(|e| bad(&e.to_string()))
}

// --- What it answers ---

/// An answer as JSON. What is not here is refused, so a brain has no way to ask
/// for anything: no keys, no text.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    #[serde(default)]
    value: Option<AnsweredValue>,
    level: AnsweredLevel,
    #[serde(default)]
    numbers: BTreeMap<String, i32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnsweredValue {
    kind: AnsweredKind,
    number: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum AnsweredKind {
    Percent,
    /// In tenths of a GB.
    Gigabytes,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum AnsweredLevel {
    Ok,
    Warn,
    Alarm,
}

fn answer_in(bytes: &[u8]) -> Result<WidgetAnswer, WidgetError> {
    let answer: Answer = serde_json::from_slice(bytes).map_err(|e| bad(&e.to_string()))?;
    let value = answer
        .value
        .map(|AnsweredValue { kind, number }| match kind {
            AnsweredKind::Percent => match u8::try_from(number) {
                Ok(percent @ 0..=100) => Ok(WidgetValue::Percent(percent)),
                _ => Err(bad(&format!("a share of {number} %"))),
            },
            AnsweredKind::Gigabytes => Ok(WidgetValue::GigabyteTenths(number)),
        })
        .transpose()?;
    if answer.numbers.len() > MAX_NUMBERS {
        return Err(bad(&format!("{} numbers", answer.numbers.len())));
    }
    let numbers = answer
        .numbers
        .into_iter()
        .map(|(name, number)| {
            // Each goes into the styles of its drawing by its name.
            let word = Word::new(&name).ok_or_else(|| bad(&format!("a number named `{name}`")))?;
            if !(-MAX_NUMBER..=MAX_NUMBER).contains(&number) {
                return Err(bad(&format!("`{name}` is {number}")));
            }
            Ok((word, number))
        })
        .collect::<Result<_, _>>()?;
    Ok(WidgetAnswer {
        value,
        level: match answer.level {
            AnsweredLevel::Ok => Level::Ok,
            AnsweredLevel::Warn => Level::Warn,
            AnsweredLevel::Alarm => Level::Alarm,
        },
        numbers,
    })
}

#[cfg(test)]
mod tests {
    use super::super::testing::{
        forever, i32_const, op, place, the_ask, the_readings, Wasm, ANSWER_AT, PAGE,
    };
    use super::*;
    use plinth_domain::testing::word;
    use plinth_domain::{Level, Readings, WidgetValue};

    const OK: &str = r#"{"level":"ok"}"#;

    fn load(wasm: &Wasm) -> Brain {
        Brain::load(&wasm.bytes()).unwrap_or_else(|why| panic!("it is refused: {why:?}"))
    }

    fn asked(wasm: &Wasm) -> Result<WidgetAnswer, WidgetError> {
        load(wasm).ask(&the_ask())
    }

    fn answered(answer: impl AsRef<[u8]>) -> Result<WidgetAnswer, WidgetError> {
        asked(&Wasm::says(answer))
    }

    /// Why it is a bad answer; any other end is told.
    fn bad(what: &str, asked: Result<WidgetAnswer, WidgetError>) -> String {
        match asked {
            Err(WidgetError::BadAnswer(why)) => why,
            other => panic!("{what}: {other:?}"),
        }
    }

    // --- A good one, which the rest change in one thing ---

    #[test]
    fn a_good_brain_answers() {
        let answer = answered(
            r#"{"value":{"kind":"percent","number":46},"level":"warn","numbers":{"fill":46,"mark":-7}}"#,
        );
        assert_eq!(
            answer,
            Ok(WidgetAnswer {
                value: Some(WidgetValue::Percent(46)),
                level: Level::Warn,
                numbers: [(word("fill"), 46), (word("mark"), -7)].into(),
            })
        );
        let memory = answered(r#"{"value":{"kind":"gigabytes","number":195},"level":"alarm"}"#);
        let memory = memory.unwrap();
        assert_eq!(memory.value, Some(WidgetValue::GigabyteTenths(195)));
        assert_eq!(memory.level, Level::Alarm);
        // Without a value it is the dash.
        assert_eq!(answered(OK).unwrap().value, None);
    }

    #[test]
    fn a_brain_is_told_what_was_read_and_what_was_chosen() {
        let told = |text: &str, ask: &WidgetAsk| {
            let answer = load(&Wasm::finds(text)).ask(ask);
            let answer = answer.unwrap_or_else(|why| panic!("{text}: {why:?}"));
            answer.numbers[&word("found")] == 1
        };
        for text in [
            r#""abi":1"#,
            r#""do":"show""#,
            r#""measure":"cpu""#,
            r#""unit":"percent""#,
            r#""cpu_warn":70"#,
            r#""memory_alarm":95"#,
            r#""cpu":{"percent":46}"#,
            r#""percent":61"#,
            r#""tenths":195"#,
            r#""total_tenths":319"#,
        ] {
            assert!(told(text, &the_ask()), "{text}");
        }
        assert!(!told(r#""percent":47"#, &the_ask()));
        // Nothing of the gestures nor of the keys.
        for text in ["keys", "gesture", "seed", "kept"] {
            assert!(!told(text, &the_ask()), "{text}");
        }
        // What was not read is not told as a zero.
        let unread = WidgetAsk {
            readings: Readings::default(),
            ..the_ask()
        };
        for text in ["percent\":", "tenths"] {
            assert!(!told(text, &unread), "{text}");
        }
        let only_cpu = WidgetAsk {
            readings: Readings {
                memory: None,
                ..the_readings()
            },
            ..the_ask()
        };
        assert!(told(r#""cpu":{"percent":46}"#, &only_cpu));
        assert!(!told("tenths", &only_cpu));
    }

    /// It adds one to a number of its own each time, and says it.
    #[test]
    fn a_brain_remembers_nothing() {
        let digit_at = ANSWER_AT + r#"{"level":"ok","numbers":{"times":"#.len() as u32;
        let counts = [
            &[op::GLOBAL_GET, 0][..],
            &i32_const(1),
            &[op::ADD, op::GLOBAL_SET, 0],
            &i32_const(digit_at as i32),
            &[op::GLOBAL_GET, 0],
            &i32_const(i32::from(b'0')),
            &[op::ADD, op::STORE_BYTE, 0, 0],
        ]
        .concat();
        let brain = load(&Wasm::says(r#"{"level":"ok","numbers":{"times":0}}"#).after(&counts));
        for _ in 0..3 {
            let answer = brain.ask(&the_ask()).unwrap();
            assert_eq!(answer.numbers[&word("times")], 1);
        }
    }

    // --- What never starts ---

    /// Each would hang if it started, which `a_start_that_hangs_is_cut` shows:
    /// it is refused for what it asks for, and none of it runs.
    #[test]
    fn a_brain_that_imports_anything_is_refused() {
        for (from, name, kind) in [
            ("wasi_snapshot_preview1", "path_open", Wasm::FUNCTION),
            ("wasi_snapshot_preview1", "sock_send", Wasm::FUNCTION),
            ("env", "fetch", Wasm::FUNCTION),
            ("env", "send_keys", Wasm::FUNCTION),
            // What the compiler of Plinth's own would ask for.
            ("env", "abort", Wasm::FUNCTION),
            ("env", "table", Wasm::TABLE),
            ("env", "memory", Wasm::MEMORY),
            ("env", "global", Wasm::GLOBAL),
        ] {
            let wasm = Wasm {
                imports: vec![(from, name, kind)],
                start: Some(forever()),
                ..Wasm::says(OK)
            };
            match Brain::load(&wasm.bytes()) {
                Err(BrainProblem::Imports(what)) => {
                    assert!(what.contains(from) && what.contains(name), "{what}");
                }
                other => panic!("{from}.{name}: {other:?}"),
            }
        }
    }

    #[test]
    fn what_is_not_a_brain_is_refused() {
        for (what, bytes) in [
            ("nothing", vec![]),
            ("text", b"(module)".to_vec()),
            ("half of one", {
                let whole = Wasm::says(OK).bytes();
                whole[..whole.len() / 2].to_vec()
            }),
        ] {
            let refused = Brain::load(&bytes);
            assert!(
                matches!(refused, Err(BrainProblem::NotAModule(_))),
                "{what}: {refused:?}"
            );
        }
        for lacks in ["memory", "alloc", "handle"] {
            let wasm = Wasm {
                without: Some(lacks),
                ..Wasm::says(OK)
            };
            let refused = Brain::load(&wasm.bytes());
            assert_eq!(refused.err(), Some(BrainProblem::Lacks(lacks)));
        }
    }

    #[test]
    fn a_brain_of_more_than_a_megabyte_is_refused() {
        const MOST: usize = 1024 * 1024;
        let mut wasm = Wasm::says(OK);
        // How much is written around the padding does not change from here on.
        wasm.padding = MOST / 2;
        let around = wasm.bytes().len() - wasm.padding;
        wasm.padding = MOST - around;
        assert_eq!(wasm.bytes().len(), MOST);
        assert!(asked(&wasm).is_ok());
        wasm.padding += 1;
        assert_eq!(
            Brain::load(&wasm.bytes()).err(),
            Some(BrainProblem::TooLarge { bytes: MOST + 1 })
        );
    }

    // --- What is cut ---

    #[test]
    fn a_brain_that_hangs_is_cut() {
        let hangs = Wasm::says(OK).after(&forever());
        assert_eq!(asked(&hangs), Err(WidgetError::OutOfTime));
        let hangs_before = Wasm {
            alloc: [forever(), i32_const(0)].concat(),
            ..Wasm::says(OK)
        };
        assert_eq!(asked(&hangs_before), Err(WidgetError::OutOfTime));
    }

    /// It is taken, since reading it runs nothing, and cut when it is asked.
    #[test]
    fn a_start_that_hangs_is_cut() {
        let hangs = Wasm {
            start: Some(forever()),
            ..Wasm::says(OK)
        };
        let brain = load(&hangs);
        assert_eq!(brain.ask(&the_ask()), Err(WidgetError::OutOfTime));
        // One that ends is not: what compiles Plinth's own brains writes one.
        let starts = Wasm {
            start: Some(vec![]),
            ..Wasm::says(OK)
        };
        assert!(asked(&starts).is_ok());
    }

    /// The limit is of each question, and not of the brain.
    #[test]
    fn each_question_has_all_its_time() {
        // Goes round a third of the work, at a unit or more each time.
        let count = |rounds: i32| {
            [
                &i32_const(rounds)[..],
                &[op::LOCAL_SET, 2, op::LOOP, op::VOID, op::LOCAL_GET, 2],
                &i32_const(-1),
                &[op::ADD, op::LOCAL_TEE, 2, op::BR_IF, 0, op::END],
            ]
            .concat()
        };
        let most = QUESTION_FUEL as i32;
        // As many rounds as units are too many, whatever a round takes.
        let long = Wasm::says(OK).after(&count(most));
        assert_eq!(asked(&long), Err(WidgetError::OutOfTime));
        // A tenth is not, however many times it is asked.
        let brain = load(&Wasm::says(OK).after(&count(most / 10)));
        for _ in 0..12 {
            assert!(brain.ask(&the_ask()).is_ok());
        }
    }

    #[test]
    fn a_cut_brain_can_be_asked_again() {
        // It hangs only with the CPU at 46.
        let found = Wasm::finds(r#""cpu":{"percent":46}"#);
        let brain = load(&found);
        assert!(brain.ask(&the_ask()).is_ok());
        let hangs = load(&Wasm::says(OK).after(&forever()));
        for _ in 0..3 {
            assert_eq!(hangs.ask(&the_ask()), Err(WidgetError::OutOfTime));
        }
        // Nor does it stop another.
        assert!(brain.ask(&the_ask()).is_ok());
    }

    #[test]
    fn too_much_memory_is_refused() {
        const MOST: u32 = 4 * 1024 * 1024 / PAGE;
        let of = |pages: u32| Wasm {
            pages,
            ..Wasm::says(OK)
        };
        assert!(asked(&of(MOST)).is_ok());
        assert_eq!(asked(&of(MOST + 1)), Err(WidgetError::OutOfMemory));
        // Asked for later, little by little or all at once.
        let grows = |pages: i32| {
            let grow = [&i32_const(pages)[..], &[op::MEMORY_GROW, 0, op::DROP]].concat();
            asked(&Wasm::says(OK).after(&grow))
        };
        assert!(grows(MOST as i32 - 1).is_ok());
        assert_eq!(grows(MOST as i32), Err(WidgetError::OutOfMemory));
        assert_eq!(grows(65535), Err(WidgetError::OutOfMemory));
    }

    /// It takes no work to make, so only its size stops it.
    #[test]
    fn a_huge_table_is_refused() {
        let of = |elements: u32| Wasm {
            table: Some(elements),
            ..Wasm::says(OK)
        };
        assert!(asked(&of(4096)).is_ok());
        for elements in [4097, 10_000_000] {
            assert_eq!(
                asked(&of(elements)),
                Err(WidgetError::OutOfMemory),
                "{elements}"
            );
        }
    }

    #[test]
    fn a_brain_that_breaks_is_told_apart() {
        let breaks = asked(&Wasm::says(OK).after(&[op::UNREACHABLE]));
        assert!(matches!(breaks, Err(WidgetError::Crashed(_))), "{breaks:?}");
        // It calls nothing that is not its own, so it only falls into itself.
        let falls = Wasm {
            handle: vec![op::LOCAL_GET, 0, op::LOCAL_GET, 1, 0x10, 1],
            ..Wasm::says(OK)
        };
        let falls = asked(&falls);
        assert!(matches!(falls, Err(WidgetError::Crashed(_))), "{falls:?}");
    }

    // --- What is not an answer ---

    #[test]
    fn a_lying_length_is_refused() {
        let gives = |at: u32, length: u32| Wasm {
            handle: place(at, length),
            ..Wasm::says(OK)
        };
        for (at, length) in [
            (PAGE - 4, 8),
            (PAGE, 1),
            (u32::MAX, 1),
            (u32::MAX, u32::MAX),
            (0, u32::MAX),
            (ANSWER_AT, 0),
        ] {
            bad(&format!("{at}, {length}"), asked(&gives(at, length)));
        }
        // Where it says the question goes is not its memory.
        for at in [PAGE as i32 - 1, -1, i32::MAX] {
            let wasm = Wasm {
                alloc: i32_const(at),
                ..Wasm::says(OK)
            };
            bad(&format!("the question at {at}"), asked(&wasm));
        }
    }

    #[test]
    fn an_answer_of_more_than_8_kb_is_bad() {
        let of = |bytes: usize| answered(format!("{OK:<bytes$}"));
        assert!(of(8192).is_ok());
        bad("8193", of(8193));
    }

    #[test]
    fn an_unknown_field_in_the_answer_is_bad() {
        for (answer, field) in [
            (r#"{"level":"ok","text":"2"}"#, "text"),
            (r#"{"level":"ok","kept":"2"}"#, "kept"),
            // No widget sends keys: there is nothing to say it with.
            (r#"{"level":"ok","steps":[{"keys":"a"}]}"#, "steps"),
            (r#"{"level":"ok","keys":"a"}"#, "keys"),
            (
                r#"{"level":"ok","value":{"kind":"percent","number":1,"of":2}}"#,
                "of",
            ),
        ] {
            let why = bad(answer, answered(answer));
            assert!(why.contains(field), "{answer}: {why}");
        }
    }

    #[test]
    fn what_makes_no_sense_is_bad() {
        for answer in [
            &b"hello"[..],
            b"{\"level\":\"ok\"",
            b"{\"level\":\"ok\"}{}",
            b"[]",
            b"null",
            b"\xff\xfe",
            b"{\"level\":\"fine\"}",
            b"{\"level\":1}",
            b"{\"level\":\"ok\",\"value\":46}",
            b"{\"level\":\"ok\",\"value\":{\"kind\":\"degrees\",\"number\":46}}",
            b"{\"level\":\"ok\",\"value\":{\"kind\":\"percent\",\"number\":-1}}",
            b"{\"level\":\"ok\",\"value\":{\"kind\":\"percent\",\"number\":256}}",
            b"{\"level\":\"ok\",\"value\":{\"kind\":\"percent\",\"number\":4.5}}",
            b"{\"level\":\"ok\",\"value\":{\"kind\":\"gigabytes\",\"number\":-1}}",
            b"{\"level\":\"ok\",\"numbers\":{\"fill\":\"46\"}}",
            b"{\"level\":\"ok\",\"numbers\":{\"fill\":4.5}}",
            b"{\"level\":\"ok\",\"numbers\":{\"Fill\":46}}",
            b"{\"level\":\"ok\",\"numbers\":{\"fill;color:red\":46}}",
            b"{\"level\":\"ok\",\"numbers\":{\"\":46}}",
        ] {
            bad(&String::from_utf8_lossy(answer), answered(answer));
        }
    }

    #[test]
    fn an_answer_has_16_numbers_at_the_most() {
        let of = |count: usize| {
            let numbers: Vec<String> = (0..count).map(|n| format!(r#""n{n}":{n}"#)).collect();
            answered(format!(
                r#"{{"level":"ok","numbers":{{{}}}}}"#,
                numbers.join(",")
            ))
        };
        assert_eq!(of(16).unwrap().numbers.len(), 16);
        bad("17", of(17));
    }

    #[test]
    fn a_number_goes_from_minus_100000_to_100000() {
        let of = |n: i64| answered(format!(r#"{{"level":"ok","numbers":{{"n":{n}}}}}"#));
        for n in [-100_000, 0, 100_000] {
            assert_eq!(i64::from(of(n).unwrap().numbers[&word("n")]), n);
        }
        for n in [-100_001, 100_001, i64::MIN, i64::MAX] {
            bad(&n.to_string(), of(n));
        }
    }

    // --- How long it takes ---

    /// Run it with `--release`, on the computer to measure.
    #[test]
    #[ignore = "measures the cage: `cargo test --release -p plinth-infra how_long -- --ignored --nocapture`"]
    fn how_long_a_question_takes() {
        let median = |brain: &Brain| {
            let mut times: Vec<std::time::Duration> = (0..200)
                .map(|_| {
                    let start = std::time::Instant::now();
                    let _ = brain.ask(&the_ask());
                    start.elapsed()
                })
                .collect();
            times.sort_unstable();
            (times[100], times[190])
        };
        let hangs = load(&Wasm::says(OK).after(&forever()));
        assert_eq!(hangs.ask(&the_ask()), Err(WidgetError::OutOfTime));
        let finds = load(&Wasm::finds(r#""total_tenths":319"#));
        assert!(finds.ask(&the_ask()).is_ok());
        for (what, brain) in [("all its work", &hangs), ("one question", &finds)] {
            let (half, most) = median(brain);
            println!("{what}: {half:?}, and 95 of each 100 under {most:?}");
        }
    }

    /// It is written as a share of a hundred, in a place as wide as that.
    #[test]
    fn a_share_goes_up_to_100() {
        let of = |n: u32| {
            answered(format!(
                r#"{{"level":"ok","value":{{"kind":"percent","number":{n}}}}}"#
            ))
        };
        assert_eq!(of(100).unwrap().value, Some(WidgetValue::Percent(100)));
        bad("101", of(101));
    }

    /// Why it failed goes to the log, and to the settings one day, with what it
    /// wrote in it.
    #[test]
    fn what_a_brain_says_of_its_failure_is_short_and_plain() {
        let name = format!("\u{202e}\\u001b\\n{}", "a".repeat(4000));
        let why = bad(
            "a name",
            answered(format!(r#"{{"level":"ok","{name}":1}}"#)),
        );
        assert!(why.contains("aaaa"), "{why}");
        assert!(why.chars().count() <= MAX_WHY, "{}", why.len());
        assert!(
            !why.chars().any(|c| c.is_control() || c == '\u{202e}'),
            "{why:?}"
        );
    }

    /// The real one, with each thing it can be asked.
    #[test]
    fn performance_meter_takes_a_small_part_of_its_work() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../plugins/performance-meter/brain.wasm"
        );
        let wasm = std::fs::read(path).expect(path);
        for (measure, unit) in [("cpu", "percent"), ("memory", "percent"), ("memory", "gb")] {
            let mut ask = the_ask();
            let brain = Brain::load(&wasm).unwrap();
            ask.params = plinth_domain::testing::values(&[
                ("measure", plinth_domain::testing::choice(measure)),
                ("unit", plinth_domain::testing::choice(unit)),
            ]);
            let asked = || {
                let mut cage = brain.cage().unwrap();
                let answer = brain.ask_in(&mut cage, &ask).unwrap();
                (answer, QUESTION_FUEL - cage.get_fuel().unwrap())
            };
            let (answer, spent) = asked();
            // The first one pays for nothing the rest do not.
            assert_eq!(asked(), (answer.clone(), spent), "{measure}, {unit}");
            println!("{measure}, {unit}: {spent} units");
            assert!(spent < QUESTION_FUEL / 20, "{measure}, {unit}: {spent}");
            let value = match (measure, unit) {
                ("cpu", _) => WidgetValue::Percent(46),
                (_, "gb") => WidgetValue::GigabyteTenths(195),
                _ => WidgetValue::Percent(61),
            };
            assert_eq!(answer.value, Some(value), "{measure}, {unit}");
        }
    }

    /// The dearest that was found, to copy its memory over and over, takes no more
    /// than what a look at a panel can wait for. The workflow of Windows runs it.
    #[test]
    #[ignore = "measures the cage: `cargo test -p plinth-infra how_long -- --ignored --nocapture`"]
    fn how_long_the_dearest_question_takes() {
        const MOST: std::time::Duration = std::time::Duration::from_millis(20);
        // `memory.copy` of nearly all of its 4 MB.
        let copies = [
            &[op::LOOP, op::VOID][..],
            &i32_const(0),
            &i32_const(100),
            &i32_const(4_000_000),
            &[0xfc, 0x0a, 0, 0, op::BR, 0, op::END],
        ]
        .concat();
        let copies = Wasm {
            pages: 4 * 1024 * 1024 / PAGE,
            ..Wasm::says(OK).after(&copies)
        };
        for (what, wasm) in [
            ("to go round", Wasm::says(OK).after(&forever())),
            ("to copy its memory", copies),
        ] {
            let brain = load(&wasm);
            let mut times: Vec<std::time::Duration> = (0..200)
                .map(|_| {
                    let start = std::time::Instant::now();
                    assert_eq!(brain.ask(&the_ask()), Err(WidgetError::OutOfTime));
                    start.elapsed()
                })
                .collect();
            times.sort_unstable();
            let (half, most) = (times[100], times[190]);
            println!("{what}, all its work: {half:?}, and 95 of each 100 under {most:?}");
            assert!(most < MOST, "{what}: {most:?}");
        }
    }

    /// Two of them would be twice the limit of one; and many small things take long
    /// to prepare, before any work is counted.
    #[test]
    fn a_brain_with_more_parts_than_it_needs_is_refused() {
        let good = Wasm {
            table: Some(1),
            ..Wasm::says(OK)
        };
        let good = good.bytes();
        assert!(Brain::load(&good).is_ok());
        let with = |section: &[u8], other: &[u8]| {
            let all: Vec<usize> = (0..good.len())
                .filter(|&at| good[at..].starts_with(section))
                .collect();
            assert_eq!(all.len(), 1, "the section is found: {section:?}");
            let (before, after) = (&good[..all[0]], &good[all[0] + section.len()..]);
            [before, other, after].concat()
        };
        let number = [0x7f, 1, 0x41, 0, op::END];
        // 1001 numbers, in 2 and 5005 bytes.
        let numbers = [&[6, 0x8f, 0x27, 0xe9, 0x07][..], &number.repeat(1001)].concat();
        for (what, bytes) in [
            (
                "two memories",
                with(&[5, 3, 1, 0, 1], &[5, 5, 2, 0, 1, 0, 1]),
            ),
            (
                "two tables",
                with(&[4, 4, 1, 0x70, 0, 1], &[4, 7, 2, 0x70, 0, 1, 0x70, 0, 1]),
            ),
            (
                "1001 numbers of its own",
                with(&[&[6, 6, 1][..], &number].concat(), &numbers),
            ),
        ] {
            let refused = Brain::load(&bytes);
            assert!(
                matches!(refused, Err(BrainProblem::NotAModule(_))),
                "{what}: {refused:?}"
            );
        }
    }
}
