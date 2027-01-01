//! What the `widget.yaml` of a template takes of the memory: a file of somebody else, so small
//! that it is read, cannot ask for much more than it weighs. It has an allocator that counts,
//! and so a file of its own.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use plinth_infra::widget_yaml::read_widget;

/// The one of the system, counting what is taken and not given back, and the most of it.
struct Counting;

static TAKEN: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let taken = TAKEN.fetch_add(layout.size(), Ordering::SeqCst) + layout.size();
        MOST.fetch_max(taken, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        TAKEN.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

const KIB: usize = 1024;

/// The most a file of 64 KiB has of the memory while it is read: room for it and for all that
/// it says, one by one.
const ROOM: usize = 32 * KIB * KIB;

/// How much is taken while `text` is read, over what there was.
fn taken_by(text: &str) -> usize {
    assert!(
        text.len() <= 64 * KIB,
        "{} is more than a file has",
        text.len()
    );
    let before = TAKEN.load(Ordering::SeqCst);
    MOST.store(before, Ordering::SeqCst);
    drop(read_widget(text));
    MOST.load(Ordering::SeqCst) - before
}

/// One test, so that nothing else takes memory meanwhile.
#[test]
fn a_file_takes_about_what_it_weighs() {
    // A text of half the file, and its name eleven thousand times: 330 MB, each a text of its
    // own. The reader of YAML counts what is repeated, and not how long it is.
    let long = "x".repeat(30_000);
    let again = "*a,".repeat(11_000);
    let in_a_list = format!("version: 1\nlong: &a \"{long}\"\nlooks: [{again}]\n");
    let as_parts: String = (0..3_000).map(|i| format!("a{i}: *a, ")).collect();
    let as_parts =
        format!("version: 1\nlong: &a \"{long}\"\nlooks: {{ radar: {{ {as_parts} }} }}\n");
    // As many wrong things as there is room for, each told.
    let wrong: String = (0..5_000).map(|i| format!("A{i}: 3, ")).collect();
    let wrong = format!("version: 1\nsettings: {{ {wrong} }}\n");
    for (what, text) in [
        ("a long text, again and again", in_a_list),
        ("the same, as parts", as_parts),
        ("nothing but wrong things", wrong),
    ] {
        let taken = taken_by(&text);
        assert!(taken <= ROOM, "{what}: {} MiB", taken / KIB / KIB);
    }
}
