//! Port of `Test_MapModel/UndoMgrTests.cs` (all 11 tests): the undo manager on its own, with the actions writing
//! to a log instead of the `StringWriter` of the C# tests. The text of the log is compared with the expected
//! text of the C# tests, including the typo `non-persisten` of the redo of non-persistent actions, which is kept.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use pp_map::map::undo::{ApplicationException, UndoMgr, UndoableAction};
use std::sync::{Arc, Mutex};

/// The text written by the actions: the `StringWriter` of the C# tests.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<String>>);

impl Log {
    /// Writes one line (`TextWriter.WriteLine`).
    fn line(&self, text: &str) {
        let mut buffer = self.0.lock().unwrap();
        buffer.push_str(text);
        buffer.push('\n');
    }

    /// Everything written so far (`StringWriter.ToString`).
    fn text(&self) -> String {
        self.0.lock().unwrap().clone()
    }
}

/// `SimpleAction`: a persistent action that writes when it is executed, undone and redone.
struct SimpleAction {
    log: Log,
    name: String,
}

/// Creates a persistent action; the constructor writes "Executing action" as the C# constructor does.
fn simple_action(log: &Log, name: &str) -> Box<dyn UndoableAction<()>> {
    log.line(&format!("Executing action '{name}'"));
    Box::new(SimpleAction { log: log.clone(), name: name.to_string() })
}

impl UndoableAction<()> for SimpleAction {
    /// Writes the undo.
    fn undo(&mut self, _target: &mut ()) {
        self.log.line(&format!("Undoing   action '{}'", self.name));
    }

    /// Writes the redo.
    fn redo(&mut self, _target: &mut ()) {
        self.log.line(&format!("Redoing   action '{}'", self.name));
    }
}

/// `NonpersistentAction`: a non-persistent action that writes when it is executed, undone and redone.
struct NonpersistentAction {
    log: Log,
    name: String,
}

/// Creates a non-persistent action; the constructor writes "Executing non-persistent action".
fn nonpersistent_action(log: &Log, name: &str) -> Box<dyn UndoableAction<()>> {
    log.line(&format!("Executing non-persistent action '{name}'"));
    Box::new(NonpersistentAction { log: log.clone(), name: name.to_string() })
}

impl UndoableAction<()> for NonpersistentAction {
    /// Non-persistent.
    fn nonpersistent(&self) -> bool {
        true
    }

    /// Writes the undo.
    fn undo(&mut self, _target: &mut ()) {
        self.log.line(&format!("Undoing   non-persistent action '{}'", self.name));
    }

    /// Writes the redo (the C# text says "non-persisten"; it is kept).
    fn redo(&mut self, _target: &mut ()) {
        self.log.line(&format!("Redoing   non-persisten action '{}'", self.name));
    }
}

/// `InitialState`: the state of a new undo manager.
#[test]
fn initial_state() {
    // Check the initial state of the undo mgr.
    let undomgr: UndoMgr<()> = UndoMgr::new(5);

    assert!(!undomgr.is_dirty());
    assert!(!undomgr.can_undo());
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());
}

/// `Clear`: clearing the undo manager.
#[test]
fn clear() {
    // Check clearing the undo mgr.
    let mut undomgr: UndoMgr<()> = UndoMgr::new(5);
    let log = Log::default();

    undomgr.begin_command(123, "command1").unwrap();
    undomgr.record_action(simple_action(&log, "action1")).unwrap();
    undomgr.record_action(simple_action(&log, "action2")).unwrap();
    undomgr.end_command(123).unwrap();

    undomgr.begin_command(124, "command2").unwrap();
    undomgr.record_action(simple_action(&log, "action3")).unwrap();
    undomgr.end_command(124).unwrap();

    undomgr.undo(&mut ()).unwrap();
    undomgr.clear().unwrap();

    assert!(!undomgr.is_dirty());
    assert!(!undomgr.can_undo());
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());
}

/// `Undo1`: basic undoing of persistent commands.
#[test]
fn undo1() {
    // Test basic undoing of persistant commands.

    let mut undomgr: UndoMgr<()> = UndoMgr::new(5);
    let writer = Log::default();

    undomgr.begin_command(23, "My first command").unwrap();
    undomgr.record_action(simple_action(&writer, "action1")).unwrap();
    undomgr.end_command(23).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "My first command");
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    assert!(!undomgr.is_dirty());
    assert!(!undomgr.can_undo());
    assert!(undomgr.can_redo());
    assert_eq!(undomgr.redo_name().unwrap(), "My first command");
    assert!(!undomgr.command_in_progress());

    undomgr.begin_command(27, "My second command").unwrap();
    undomgr.record_action(simple_action(&writer, "action2")).unwrap();
    undomgr.record_action(simple_action(&writer, "action3")).unwrap();
    undomgr.end_command(27).unwrap();

    undomgr.begin_command(28, "My third command").unwrap();
    undomgr.record_action(simple_action(&writer, "action4")).unwrap();
    undomgr.record_action(simple_action(&writer, "action5")).unwrap();
    undomgr.record_action(simple_action(&writer, "action6")).unwrap();
    undomgr.end_command(28).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "My third command");
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "My second command");
    assert!(undomgr.can_redo());
    assert_eq!(undomgr.redo_name().unwrap(), "My third command");
    assert!(!undomgr.command_in_progress());

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    assert!(!undomgr.is_dirty());
    assert!(!undomgr.can_undo());
    assert!(undomgr.can_redo());
    assert_eq!(undomgr.redo_name().unwrap(), "My second command");
    assert!(!undomgr.command_in_progress());

    assert_eq!(
        writer.text(),
        "Executing action 'action1'
Undo
Undoing   action 'action1'
Executing action 'action2'
Executing action 'action3'
Executing action 'action4'
Executing action 'action5'
Executing action 'action6'
Undo
Undoing   action 'action6'
Undoing   action 'action5'
Undoing   action 'action4'
Undo
Undoing   action 'action3'
Undoing   action 'action2'
"
    );
}

/// `Redo1`: basic redoing of persistent commands.
#[test]
fn redo1() {
    // Test basic redoing of persistant commands.

    let mut undomgr: UndoMgr<()> = UndoMgr::new(5);
    let writer = Log::default();

    undomgr.begin_command(23, "My first command").unwrap();
    undomgr.record_action(simple_action(&writer, "action1")).unwrap();
    undomgr.end_command(23).unwrap();

    undomgr.begin_command(27, "My second command").unwrap();
    undomgr.record_action(simple_action(&writer, "action2")).unwrap();
    undomgr.record_action(simple_action(&writer, "action3")).unwrap();
    undomgr.end_command(27).unwrap();

    undomgr.begin_command(28, "My third command").unwrap();
    undomgr.record_action(simple_action(&writer, "action4")).unwrap();
    undomgr.record_action(simple_action(&writer, "action5")).unwrap();
    undomgr.record_action(simple_action(&writer, "action6")).unwrap();
    undomgr.end_command(28).unwrap();

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();
    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "My first command");
    assert!(undomgr.can_redo());
    assert_eq!(undomgr.redo_name().unwrap(), "My second command");
    assert!(!undomgr.command_in_progress());

    writer.line("Redo");
    undomgr.redo(&mut ()).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "My second command");
    assert!(undomgr.can_redo());
    assert_eq!(undomgr.redo_name().unwrap(), "My third command");
    assert!(!undomgr.command_in_progress());

    writer.line("Redo");
    undomgr.redo(&mut ()).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "My third command");
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "My second command");
    assert!(undomgr.can_redo());
    assert_eq!(undomgr.redo_name().unwrap(), "My third command");
    assert!(!undomgr.command_in_progress());

    undomgr.begin_command(28, "My fourth command").unwrap();
    undomgr.record_action(simple_action(&writer, "action7")).unwrap();
    undomgr.end_command(28).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "My fourth command");
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "My second command");
    assert!(undomgr.can_redo());
    assert_eq!(undomgr.redo_name().unwrap(), "My fourth command");
    assert!(!undomgr.command_in_progress());

    writer.line("Redo");
    undomgr.redo(&mut ()).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "My fourth command");
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());

    assert_eq!(
        writer.text(),
        "Executing action 'action1'
Executing action 'action2'
Executing action 'action3'
Executing action 'action4'
Executing action 'action5'
Executing action 'action6'
Undo
Undoing   action 'action6'
Undoing   action 'action5'
Undoing   action 'action4'
Undo
Undoing   action 'action3'
Undoing   action 'action2'
Redo
Redoing   action 'action2'
Redoing   action 'action3'
Redo
Redoing   action 'action4'
Redoing   action 'action5'
Redoing   action 'action6'
Undo
Undoing   action 'action6'
Undoing   action 'action5'
Undoing   action 'action4'
Executing action 'action7'
Undo
Undoing   action 'action7'
Redo
Redoing   action 'action7'
"
    );
}

/// `Rollback1`: basic rollback of persistent commands.
#[test]
fn rollback1() {
    // Test basic rollback of persistant commands.

    let mut undomgr: UndoMgr<()> = UndoMgr::new(5);
    let writer = Log::default();

    undomgr.begin_command(23, "My first command").unwrap();
    undomgr.record_action(simple_action(&writer, "action1")).unwrap();
    assert!(!undomgr.can_undo());
    assert!(!undomgr.can_redo());
    assert!(undomgr.command_in_progress());
    assert_eq!(undomgr.command_in_progress_name().unwrap(), "My first command");

    writer.line("Rollback");
    undomgr.rollback(&mut ()).unwrap();

    assert!(!undomgr.is_dirty());
    assert!(!undomgr.can_undo());
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());

    undomgr.begin_command(27, "My second command").unwrap();
    undomgr.record_action(simple_action(&writer, "action2")).unwrap();
    undomgr.record_action(simple_action(&writer, "action3")).unwrap();
    undomgr.end_command(27).unwrap();

    undomgr.begin_command(28, "My third command").unwrap();
    undomgr.record_action(simple_action(&writer, "action4")).unwrap();
    undomgr.record_action(simple_action(&writer, "action5")).unwrap();
    undomgr.record_action(simple_action(&writer, "action6")).unwrap();
    undomgr.end_command(28).unwrap();

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    undomgr.begin_command(29, "My fourth command").unwrap();
    undomgr.record_action(simple_action(&writer, "action7")).unwrap();
    undomgr.record_action(simple_action(&writer, "action8")).unwrap();

    writer.line("Rollback");
    undomgr.rollback(&mut ()).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "My second command");
    assert!(undomgr.can_redo());
    assert_eq!(undomgr.redo_name().unwrap(), "My third command");
    assert!(!undomgr.command_in_progress());

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    assert!(!undomgr.is_dirty());
    assert!(!undomgr.can_undo());
    assert!(undomgr.can_redo());
    assert_eq!(undomgr.redo_name().unwrap(), "My second command");
    assert!(!undomgr.command_in_progress());

    writer.line("Redo");
    undomgr.redo(&mut ()).unwrap();
    writer.line("Redo");
    undomgr.redo(&mut ()).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "My third command");
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());

    assert_eq!(
        writer.text(),
        "Executing action 'action1'
Rollback
Undoing   action 'action1'
Executing action 'action2'
Executing action 'action3'
Executing action 'action4'
Executing action 'action5'
Executing action 'action6'
Undo
Undoing   action 'action6'
Undoing   action 'action5'
Undoing   action 'action4'
Executing action 'action7'
Executing action 'action8'
Rollback
Undoing   action 'action8'
Undoing   action 'action7'
Undo
Undoing   action 'action3'
Undoing   action 'action2'
Redo
Redoing   action 'action2'
Redoing   action 'action3'
Redo
Redoing   action 'action4'
Redoing   action 'action5'
Redoing   action 'action6'
"
    );
}

/// `Nonpersistent1`: recording a non-persistent action or command, initially, preserves the initial state.
#[test]
fn nonpersistent1() {
    // Initially recording a non-persistent action or command
    // should preserve initial state.
    let mut undomgr: UndoMgr<()> = UndoMgr::new(5);
    let writer = Log::default();

    undomgr.record_action(nonpersistent_action(&writer, "foo")).unwrap();
    assert!(!undomgr.is_dirty());
    assert!(!undomgr.can_undo());
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());

    undomgr.begin_command(17, "My command").unwrap();
    undomgr.record_action(nonpersistent_action(&writer, "foo")).unwrap();
    undomgr.record_action(nonpersistent_action(&writer, "bar")).unwrap();
    assert!(!undomgr.is_dirty());
    assert!(!undomgr.can_undo());
    assert!(!undomgr.can_redo());
    assert!(undomgr.command_in_progress());
    undomgr.end_command(17).unwrap();

    assert!(!undomgr.is_dirty());
    assert!(!undomgr.can_undo());
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());

    assert_eq!(
        writer.text(),
        "Executing non-persistent action 'foo'
Executing non-persistent action 'foo'
Executing non-persistent action 'bar'
"
    );
}

/// `MarkClean`: marking clean works.
#[test]
fn mark_clean() {
    // Test that marking clean works.
    let mut undomgr: UndoMgr<()> = UndoMgr::new(5);
    let writer = Log::default();

    assert!(!undomgr.is_dirty());
    assert!(!undomgr.can_undo());
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());

    undomgr.begin_command(99, "command #1").unwrap();
    undomgr.record_action(simple_action(&writer, "action1")).unwrap();
    undomgr.record_action(simple_action(&writer, "action2")).unwrap();
    undomgr.end_command(99).unwrap();

    undomgr.begin_command(98, "command #2").unwrap();
    undomgr.record_action(simple_action(&writer, "action3")).unwrap();
    undomgr.record_action(simple_action(&writer, "action4")).unwrap();
    undomgr.end_command(98).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert!(!undomgr.can_redo());

    undomgr.mark_clean().unwrap();

    assert!(!undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert!(!undomgr.can_redo());

    undomgr.begin_command(97, "command #3").unwrap();
    undomgr.record_action(simple_action(&writer, "action5")).unwrap();
    undomgr.record_action(simple_action(&writer, "action6")).unwrap();
    undomgr.end_command(97).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert!(!undomgr.can_redo());

    undomgr.undo(&mut ()).unwrap();

    assert!(!undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert!(undomgr.can_redo());

    undomgr.undo(&mut ()).unwrap();
    assert!(undomgr.is_dirty());
    undomgr.undo(&mut ()).unwrap();
    assert!(undomgr.is_dirty());
    assert!(!undomgr.can_undo());

    undomgr.redo(&mut ()).unwrap();
    assert!(undomgr.is_dirty());
    undomgr.redo(&mut ()).unwrap();
    assert!(!undomgr.is_dirty());

    undomgr.undo(&mut ()).unwrap();
    assert!(undomgr.is_dirty());

    undomgr.mark_clean().unwrap();
    assert!(!undomgr.is_dirty());

    undomgr.redo(&mut ()).unwrap();
    assert!(undomgr.is_dirty());

    undomgr.redo(&mut ()).unwrap();
    assert!(undomgr.is_dirty());
}

/// `MarkDirty`: marking dirty works, the inverse of `MarkClean`.
#[test]
fn mark_dirty() {
    // Test that marking dirty works. This is the inverse of MarkClean, and is used
    // by crash recovery to say "these in-memory contents differ from the file".
    let mut undomgr: UndoMgr<()> = UndoMgr::new(5);
    let writer = Log::default();

    // A freshly created undo manager is clean.
    assert!(!undomgr.is_dirty());

    // Marking dirty with no commands recorded still makes it dirty.
    undomgr.mark_dirty().unwrap();
    assert!(undomgr.is_dirty());

    // And MarkClean puts it back.
    undomgr.mark_clean().unwrap();
    assert!(!undomgr.is_dirty());

    // Record some commands, then mark clean, then dirty again.
    undomgr.begin_command(99, "command #1").unwrap();
    undomgr.record_action(simple_action(&writer, "action1")).unwrap();
    undomgr.end_command(99).unwrap();

    assert!(undomgr.is_dirty());
    undomgr.mark_clean().unwrap();
    assert!(!undomgr.is_dirty());
    undomgr.mark_dirty().unwrap();
    assert!(undomgr.is_dirty());

    // Marking dirty doesn't disturb the undo/redo state.
    assert!(undomgr.can_undo());
    assert!(!undomgr.can_redo());

    // Marking dirty twice is harmless.
    undomgr.mark_dirty().unwrap();
    assert!(undomgr.is_dirty());

    // Cannot mark dirty in the middle of a command.
    undomgr.begin_command(98, "command #2").unwrap();
    assert!(matches!(undomgr.mark_dirty(), Err(ApplicationException { .. })));
    undomgr.end_command(98).unwrap();
}

/// `EmptyCommand`: an empty command is discarded.
#[test]
fn empty_command() {
    // Check clearing the undo mgr.
    let mut undomgr: UndoMgr<()> = UndoMgr::new(5);
    let writer = Log::default();

    undomgr.begin_command(123, "command1").unwrap();
    undomgr.end_command(123).unwrap();

    assert!(!undomgr.is_dirty());
    assert!(!undomgr.can_undo());
    assert!(!undomgr.can_redo());
    assert!(!undomgr.command_in_progress());

    undomgr.begin_command(124, "command2").unwrap();
    undomgr.record_action(simple_action(&writer, "action3")).unwrap();
    undomgr.record_action(simple_action(&writer, "action4")).unwrap();
    undomgr.end_command(124).unwrap();

    undomgr.begin_command(125, "command3").unwrap();
    undomgr.record_action(simple_action(&writer, "action5")).unwrap();
    undomgr.record_action(simple_action(&writer, "action6")).unwrap();
    undomgr.end_command(125).unwrap();

    undomgr.undo(&mut ()).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "command2");
    assert!(undomgr.can_redo());
    assert_eq!(undomgr.redo_name().unwrap(), "command3");
    assert!(!undomgr.command_in_progress());

    undomgr.begin_command(126, "command4").unwrap();
    undomgr.end_command(126).unwrap();

    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert_eq!(undomgr.undo_name().unwrap(), "command2");
    assert!(undomgr.can_redo());
    assert_eq!(undomgr.redo_name().unwrap(), "command3");
    assert!(!undomgr.command_in_progress());
}

/// `FullQueue`: when the queue is full, the oldest commands are forgotten.
#[test]
fn full_queue() {
    let mut undomgr: UndoMgr<()> = UndoMgr::new(3);
    let writer = Log::default();

    undomgr.begin_command(124, "command1").unwrap();
    undomgr.record_action(simple_action(&writer, "action1")).unwrap();
    undomgr.record_action(simple_action(&writer, "action2")).unwrap();
    undomgr.end_command(124).unwrap();

    undomgr.begin_command(125, "command2").unwrap();
    undomgr.record_action(simple_action(&writer, "action3")).unwrap();
    undomgr.record_action(simple_action(&writer, "action4")).unwrap();
    undomgr.end_command(125).unwrap();

    undomgr.begin_command(126, "command3").unwrap();
    undomgr.record_action(simple_action(&writer, "action5")).unwrap();
    undomgr.record_action(simple_action(&writer, "action6")).unwrap();
    undomgr.end_command(126).unwrap();

    undomgr.begin_command(127, "command4").unwrap();
    undomgr.record_action(simple_action(&writer, "action7")).unwrap();
    undomgr.record_action(simple_action(&writer, "action8")).unwrap();
    undomgr.end_command(127).unwrap();

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    assert!(undomgr.is_dirty());
    assert!(!undomgr.can_undo());
    assert!(undomgr.can_redo());
    assert_eq!(undomgr.redo_name().unwrap(), "command2");

    writer.line("Redo");
    undomgr.redo(&mut ()).unwrap();

    writer.line("Redo");
    undomgr.redo(&mut ()).unwrap();

    writer.line("Redo");
    undomgr.redo(&mut ()).unwrap();

    assert_eq!(undomgr.undo_name().unwrap(), "command4");
    assert!(undomgr.is_dirty());
    assert!(undomgr.can_undo());
    assert!(!undomgr.can_redo());

    assert_eq!(
        writer.text(),
        "Executing action 'action1'
Executing action 'action2'
Executing action 'action3'
Executing action 'action4'
Executing action 'action5'
Executing action 'action6'
Executing action 'action7'
Executing action 'action8'
Undo
Undoing   action 'action8'
Undoing   action 'action7'
Undo
Undoing   action 'action6'
Undoing   action 'action5'
Undo
Undoing   action 'action4'
Undoing   action 'action3'
Redo
Redoing   action 'action3'
Redoing   action 'action4'
Redo
Redoing   action 'action5'
Redoing   action 'action6'
Redo
Redoing   action 'action7'
Redoing   action 'action8'
"
    );
}

/// `Nonpersistent2`: non-persistent actions recorded inside and outside commands, with undo and redo.
#[test]
fn nonpersistent2() {
    // Initially recording a non-persistent action or command
    // should preserve initial state.
    let mut undomgr: UndoMgr<()> = UndoMgr::new(5);
    let writer = Log::default();

    undomgr.begin_command(17, "Command1").unwrap();
    undomgr.record_action(nonpersistent_action(&writer, "action1")).unwrap();
    undomgr.record_action(simple_action(&writer, "action2")).unwrap();
    undomgr.record_action(nonpersistent_action(&writer, "action3")).unwrap();
    undomgr.end_command(17).unwrap();
    undomgr.record_action(nonpersistent_action(&writer, "action4")).unwrap();
    undomgr.record_action(nonpersistent_action(&writer, "action5")).unwrap();

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    writer.line("Redo");
    undomgr.redo(&mut ()).unwrap();

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    writer.line("Redo");
    undomgr.redo(&mut ()).unwrap();

    undomgr.record_action(nonpersistent_action(&writer, "action6")).unwrap();

    undomgr.begin_command(18, "Command2").unwrap();
    undomgr.record_action(nonpersistent_action(&writer, "action7")).unwrap();
    undomgr.record_action(simple_action(&writer, "action8")).unwrap();
    undomgr.record_action(nonpersistent_action(&writer, "action9")).unwrap();
    undomgr.end_command(18).unwrap();

    writer.line("Undo");
    undomgr.undo(&mut ()).unwrap();

    writer.line("Redo");
    undomgr.redo(&mut ()).unwrap();

    assert_eq!(
        writer.text(),
        "Executing non-persistent action 'action1'
Executing action 'action2'
Executing non-persistent action 'action3'
Executing non-persistent action 'action4'
Executing non-persistent action 'action5'
Undo
Undoing   non-persistent action 'action5'
Undoing   non-persistent action 'action4'
Undoing   non-persistent action 'action3'
Undoing   action 'action2'
Undoing   non-persistent action 'action1'
Redo
Redoing   non-persisten action 'action1'
Redoing   action 'action2'
Redoing   non-persisten action 'action3'
Redoing   non-persisten action 'action4'
Redoing   non-persisten action 'action5'
Undo
Undoing   non-persistent action 'action5'
Undoing   non-persistent action 'action4'
Undoing   non-persistent action 'action3'
Undoing   action 'action2'
Undoing   non-persistent action 'action1'
Redo
Redoing   non-persisten action 'action1'
Redoing   action 'action2'
Redoing   non-persisten action 'action3'
Redoing   non-persisten action 'action4'
Redoing   non-persisten action 'action5'
Executing non-persistent action 'action6'
Executing non-persistent action 'action7'
Executing action 'action8'
Executing non-persistent action 'action9'
Undo
Undoing   non-persistent action 'action9'
Undoing   action 'action8'
Undoing   non-persistent action 'action7'
Redo
Redoing   non-persisten action 'action7'
Redoing   action 'action8'
Redoing   non-persisten action 'action9'
"
    );
}
