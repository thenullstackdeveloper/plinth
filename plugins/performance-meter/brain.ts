// The brain of Performance Meter: the load of the CPU or the memory in use, and how it stands against its two limits.
//
// Plinth puts a question in the memory `alloc` gives and calls `handle`, which gives back where the answer is. Both are
// JSON; what goes in each is in `docs/architecture.md`, "Widgets". A brain is made for one question and thrown away, so
// it keeps nothing and frees nothing. Plinth writes the question, always with the same names and without spaces, so it
// is enough to look for them.

/** Where the answer is written. None is as long as this. */
const ANSWER: usize = memory.data(256);

let question: usize = 0;
let questionEnd: usize = 0;
let answerEnd: usize = ANSWER;

export function alloc(length: i32): usize {
  return heap.alloc(length);
}

export function handle(at: usize, length: i32): u64 {
  question = at;
  questionEnd = at + length;

  const isMemory = after(after(question, '"params":'), '"measure":"memory"') != 0;
  const readings = after(question, '"readings":');
  const reading = after(readings, isMemory ? '"memory":' : '"cpu":');
  const settings = after(question, '"settings":');
  const warn = numberAt(after(settings, isMemory ? '"memory_warn":' : '"cpu_warn":'));
  const alarm = numberAt(after(settings, isMemory ? '"memory_alarm":' : '"cpu_alarm":'));

  const isRead = reading != 0;
  // The drawing and the limits go in percent, whatever the number is in.
  const fill = isRead ? numberAt(after(reading, '"percent":')) : 0;
  const isAlarm = isRead && fill >= alarm;
  const isWarn = isRead && !isAlarm && fill >= warn;
  // The dot of its ten turns red; under ten there is none, so it is the first.
  const mark = isWarn ? max(1, warn / 10) : 0;

  write("{");
  if (isRead) {
    const isGigabytes = isMemory && after(question, '"unit":"gb"') != 0;
    write('"value":{"kind":"');
    write(isGigabytes ? "gigabytes" : "percent");
    write('","number":');
    writeNumber(isGigabytes ? numberAt(after(reading, '"tenths":')) : fill);
    write("},");
  }
  write('"level":"');
  write(isAlarm ? "alarm" : isWarn ? "warn" : "ok");
  write('","numbers":{"fill":');
  writeNumber(fill);
  write(',"points":');
  writeNumber(fill / 10);
  write(',"mark":');
  writeNumber(mark);
  write(',"warn":');
  writeNumber(warn);
  write(',"alarm":');
  writeNumber(alarm);
  write("}}");
  return ((ANSWER as u64) << 32) | ((answerEnd - ANSWER) as u64);
}

/** What comes after `text` in the question, from `from` on; 0 if it is not there, or `from` is 0. */
function after(from: usize, text: string): usize {
  if (from == 0) return 0;
  const length = text.length;
  for (let at = from; at + length <= questionEnd; at++) {
    let same = 0;
    while (same < length && load<u8>(at + same) == text.charCodeAt(same)) same++;
    if (same == length) return at + length;
  }
  return 0;
}

/** The whole number written at `at`; 0 if `at` is 0. */
function numberAt(at: usize): i32 {
  if (at == 0) return 0;
  const isNegative = load<u8>(at) == 0x2d;
  if (isNegative) at++;
  let number = 0;
  for (; at < questionEnd; at++) {
    const digit = <i32>load<u8>(at) - 0x30;
    if (digit < 0 || digit > 9) break;
    number = number * 10 + digit;
  }
  return isNegative ? -number : number;
}

function write(text: string): void {
  for (let i = 0; i < text.length; i++) store<u8>(answerEnd++, <u8>text.charCodeAt(i));
}

function writeNumber(number: i32): void {
  if (number < 0) {
    write("-");
    number = -number;
  }
  if (number > 9) writeNumber(number / 10);
  store<u8>(answerEnd++, <u8>(0x30 + (number % 10)));
}
