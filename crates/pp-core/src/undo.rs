//! Undo and redo (`MapModel/UndoMgr.cs`): the [`UndoMgr`] keeps the commands that can be undone and redone,
//! supports rolling back the command in progress after an error, and tracks whether the document is dirty.
//!
//! A command has a user-visible name and is made of actions ([`UndoableAction`]). The manager owns the actions as
//! boxed trait objects. The actions are data: they hold no reference to what they change. The manager is generic over
//! the target `T` that the actions apply to (the stores of an event database, a single object store) and
//! [`UndoMgr::undo`], [`UndoMgr::redo`] and [`UndoMgr::rollback`] take that target. So the manager and its
//! actions are `Send + Sync`, and an action cannot re-enter the manager while it is undone or redone. The C# `ApplicationException` of a misused manager is
//! an [`ApplicationException`] error here. The `Trace` output of the C# code is not reproduced.

use crate::errors::ApplicationException;
/// One change of a target `T` that can be undone and redone. One or more persistent actions make up a command.
/// The action holds the data of the change, not the target: the target is passed in when it is applied.
pub trait UndoableAction<T: ?Sized>: Send + Sync {
    /// A non-persistent action, like changing the selection or the view, does not affect the persistent state
    /// and so does not change the dirty state. It can be recorded outside a command, and a command made only of
    /// non-persistent actions is folded into the previous command. The default is persistent.
    fn nonpersistent(&self) -> bool {
        false
    }

    /// Undoes the action on the target.
    fn undo(&mut self, target: &mut T);

    /// Redoes the action on the target.
    fn redo(&mut self, target: &mut T);
}

/// A command: the user-visible unit of undo, made of one or more actions.
struct Command<T: ?Sized> {
    /// The actions from first to last as originally done.
    actions: Vec<Box<dyn UndoableAction<T>>>,
    /// The name of the command; `None` for the start command, which cannot be undone.
    name: Option<String>,
    /// Is the state dirty after this command?
    is_dirty: bool,
    /// Merge with the previous command when ended?
    merge_with_last: bool,
}

impl<T: ?Sized> Command<T> {
    /// Begins a new command (dirty, no actions).
    fn new(name: Option<String>, merge_with_last: bool) -> Command<T> {
        Command { actions: Vec::new(), name, is_dirty: true, merge_with_last }
    }

    /// True when the command has no actions.
    fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }

    /// True when all actions are non-persistent.
    fn is_nonpersistent(&self) -> bool {
        self.actions.iter().all(|a| a.nonpersistent())
    }

    /// Moves all actions of another command to the end of this one, optionally taking its name.
    fn merge_command(&mut self, other: &mut Command<T>, take_other_name: bool) {
        self.actions.append(&mut other.actions);
        if take_other_name && other.name.is_some() {
            self.name = other.name.take();
        }
    }

    /// Undoes all actions, last first.
    fn undo(&mut self, target: &mut T) {
        for action in self.actions.iter_mut().rev() {
            action.undo(target);
        }
    }

    /// Redoes all actions, first first.
    fn redo(&mut self, target: &mut T) {
        for action in self.actions.iter_mut() {
            action.redo(target);
        }
    }
}

/// Handles undo and redo, rollback of the current command, and the dirty bit, for actions on a target `T`.
pub struct UndoMgr<T: ?Sized = ()> {
    /// Maximum number of commands in the undoable list.
    max_commands: usize,
    /// The commands, most recent first. Index `last_executed` is the most recent command still done; it is
    /// zero unless some undo has been done.
    commands: Vec<Command<T>>,
    /// Index of the most recent command that has not been undone.
    last_executed: usize,
    /// The command being executed, if any.
    current_command: Option<Command<T>>,
    /// Cookie of the current command.
    current_cookie: i32,
    /// True in the middle of an undo, a redo or a rollback.
    in_undo_or_redo: bool,
}

impl<T: ?Sized> UndoMgr<T> {
    /// Creates a manager that keeps at most `max_commands` commands. The document starts clean.
    pub fn new(max_commands: usize) -> UndoMgr<T> {
        let mut mgr = UndoMgr {
            max_commands,
            commands: Vec::new(),
            last_executed: 0,
            current_command: None,
            current_cookie: 0,
            in_undo_or_redo: false,
        };
        mgr.reset();
        mgr
    }

    /// Empties the command list and puts the start command in it.
    fn reset(&mut self) {
        self.commands.clear();
        // The special "start command", which cannot be undone, holds the dirty bit.
        let mut start_command = Command::new(None, false);
        start_command.is_dirty = false;
        self.commands.push(start_command);
        self.last_executed = 0;
    }

    /// True when `last_executed` designates a command.
    fn has_current(&self) -> bool {
        !self.commands.is_empty() && self.last_executed < self.commands.len()
    }

    /// Is the state of the document dirty? It is clean right after creation or [`UndoMgr::clear`], after
    /// [`UndoMgr::mark_clean`], and when undoing or redoing to such a point (`IsDirty`).
    pub fn is_dirty(&self) -> bool {
        if self.has_current() { self.commands[self.last_executed].is_dirty } else { true }
    }

    /// Marks the state as clean; used after saving. Undoing back to this state makes it clean again
    /// (`MarkClean`). An error while a command is in progress.
    pub fn mark_clean(&mut self) -> Result<(), ApplicationException> {
        if self.command_in_progress() {
            return Err(ApplicationException::new("Cannot mark as clean when inside a command."));
        }
        // All other commands must make the document dirty.
        for c in &mut self.commands {
            c.is_dirty = true;
        }
        // The last command made the document clean. When every command was undone there is none to mark:
        // `commands[lastExecuted]` throws in C#, so this is an error, and the document stays dirty everywhere.
        if !self.commands.is_empty() {
            let Some(command) = self.commands.get_mut(self.last_executed) else {
                return Err(ApplicationException::new("Cannot mark as clean when every command is undone."));
            };
            command.is_dirty = false;
        }
        Ok(())
    }

    /// Marks the state as dirty without any change having been made, the exact inverse of
    /// [`UndoMgr::mark_clean`] (`MarkDirty`). An error while a command is in progress.
    pub fn mark_dirty(&mut self) -> Result<(), ApplicationException> {
        if self.command_in_progress() {
            return Err(ApplicationException::new("Cannot mark as dirty when inside a command."));
        }
        if self.has_current() {
            self.commands[self.last_executed].is_dirty = true;
        }
        Ok(())
    }

    /// Clears the undo manager; used when a new document is loaded (`Clear`). An error while a command is in
    /// progress.
    pub fn clear(&mut self) -> Result<(), ApplicationException> {
        if self.command_in_progress() {
            return Err(ApplicationException::new(format!(
                "Command with cookie {} is already in progress.",
                self.current_cookie
            )));
        }
        self.reset();
        Ok(())
    }

    /// Begins a command with a user-visible name. The cookie only checks that each `end_command` pairs with its
    /// `begin_command` (`BeginCommand`). Commands cannot be nested.
    pub fn begin_command(&mut self, cookie: i32, name: &str) -> Result<(), ApplicationException> {
        if self.command_in_progress() {
            return Err(ApplicationException::new(format!(
                "Command with cookie {} is already in progress.",
                self.current_cookie
            )));
        }
        self.current_cookie = cookie;
        self.current_command = Some(Command::new(Some(name.to_string()), false));
        Ok(())
    }

    /// Reopens the last command: what is recorded now is merged into it, optionally with a new name
    /// (`ReopenLastCommand`). The caller must make sure there is a command to add to.
    pub fn reopen_last_command(&mut self, new_cookie: i32, new_name: Option<&str>) -> Result<(), ApplicationException> {
        if !self.has_current() {
            return Err(ApplicationException::new("No existing commands to reopen"));
        }
        self.current_cookie = new_cookie;
        self.current_command = Some(Command::new(new_name.map(str::to_string), true));
        Ok(())
    }

    /// Ends a command. The cookie must be the one passed to `begin_command` (`EndCommand`).
    pub fn end_command(&mut self, cookie: i32) -> Result<(), ApplicationException> {
        if !self.command_in_progress() {
            return Err(ApplicationException::new("EndCommand called while no command is in progress."));
        }
        if self.current_cookie != cookie {
            return Err(ApplicationException::new(format!(
                "Wrong cookie -- Command with cookie {} is in progress.",
                self.current_cookie
            )));
        }

        // Back to the state with no command in progress.
        let Some(mut recorded) = self.current_command.take() else {
            return Ok(());
        };
        self.current_cookie = -1;

        // An empty command is discarded.
        if recorded.is_empty() {
            return Ok(());
        }

        // A command of only non-persistent actions is merged; with no command to merge into it is discarded.
        if recorded.is_nonpersistent() {
            if self.has_current() {
                let index = self.last_executed;
                self.commands[index].merge_command(&mut recorded, false);
            }
            return Ok(());
        }

        // A command that asked to be merged is merged. Otherwise it is added.
        if recorded.merge_with_last && self.has_current() {
            let index = self.last_executed;
            self.commands[index].merge_command(&mut recorded, true);
            return Ok(());
        }

        // The command changes persistent state. First discard the commands that were undone, so they cannot be
        // redone.
        if !self.commands.is_empty() && self.last_executed > 0 {
            self.commands.drain(0..self.last_executed);
            self.last_executed = 0;
        }

        // Add the command at the front.
        self.commands.insert(0, recorded);
        self.last_executed = 0;

        // Limit the length of the undo stack.
        if self.commands.len() > self.max_commands {
            self.commands.truncate(self.max_commands);
        }
        Ok(())
    }

    /// Records an action. A persistent action must be recorded inside a command; a non-persistent action can be
    /// recorded inside or outside a command. While undoing or redoing, recording is ignored (`RecordAction`).
    pub fn record_action(&mut self, action: Box<dyn UndoableAction<T>>) -> Result<(), ApplicationException> {
        if self.in_undo_or_redo {
            return Ok(());
        }
        if !action.nonpersistent() && !self.command_in_progress() {
            return Err(ApplicationException::new("Cannot record a persistent action outside of a command."));
        }
        if let Some(command) = self.current_command.as_mut() {
            command.actions.push(action);
        } else if self.has_current() {
            // A non-persistent action added to the last thing done.
            let index = self.last_executed;
            self.commands[index].actions.push(action);
        }
        Ok(())
    }

    /// Is a command in progress? (`CommandInProgress`)
    pub fn command_in_progress(&self) -> bool {
        self.current_command.is_some()
    }

    /// Is an undo or redo in progress? (`DoingUndoOrRedo`)
    pub fn doing_undo_or_redo(&self) -> bool {
        self.in_undo_or_redo
    }

    /// The name of the command in progress (`CommandInProgressName`). An error when there is none.
    pub fn command_in_progress_name(&self) -> Result<String, ApplicationException> {
        match &self.current_command {
            Some(command) => Ok(command.name.clone().unwrap_or_default()),
            None => Err(ApplicationException::new("No command in progress.")),
        }
    }

    /// Rolls back the command in progress and gets back to the state with no command in progress (`Rollback`). The
    /// actions are undone on `target`.
    pub fn rollback(&mut self, target: &mut T) -> Result<(), ApplicationException> {
        let Some(mut command) = self.current_command.take() else {
            return Err(ApplicationException::new("Rollback called while no command is in progress."));
        };
        let saved = self.in_undo_or_redo;
        self.in_undo_or_redo = true;
        command.undo(target);
        self.in_undo_or_redo = saved;
        self.current_cookie = -1;
        Ok(())
    }

    /// Can an undo be done? (`CanUndo`) Not while a command is in progress, and not for the start command.
    pub fn can_undo(&self) -> bool {
        if self.command_in_progress() {
            return false;
        }
        if self.has_current() { self.commands[self.last_executed].name.is_some() } else { false }
    }

    /// The name of the next command to undo (`UndoName`). An error when no undo can be done.
    pub fn undo_name(&self) -> Result<String, ApplicationException> {
        if !self.can_undo() {
            return Err(ApplicationException::new("Can't undo in this state."));
        }
        Ok(self.commands[self.last_executed].name.clone().unwrap_or_default())
    }

    /// Undoes the last command on `target` (`Undo`).
    pub fn undo(&mut self, target: &mut T) -> Result<(), ApplicationException> {
        if !self.can_undo() {
            return Err(ApplicationException::new("Can't undo in this state."));
        }
        let saved = self.in_undo_or_redo;
        self.in_undo_or_redo = true;
        let index = self.last_executed;
        self.commands[index].undo(target);
        self.in_undo_or_redo = saved;
        self.last_executed += 1;
        Ok(())
    }

    /// Can a redo be done? (`CanRedo`) Not while a command is in progress.
    pub fn can_redo(&self) -> bool {
        if self.command_in_progress() {
            return false;
        }
        !self.commands.is_empty() && self.last_executed > 0
    }

    /// The name of the next command to redo (`RedoName`). An error when no redo can be done.
    pub fn redo_name(&self) -> Result<String, ApplicationException> {
        if !self.can_redo() {
            return Err(ApplicationException::new("Can't redo in this state."));
        }
        Ok(self.commands[self.last_executed - 1].name.clone().unwrap_or_default())
    }

    /// Redoes the command that was last undone on `target` (`Redo`).
    pub fn redo(&mut self, target: &mut T) -> Result<(), ApplicationException> {
        if !self.can_redo() {
            return Err(ApplicationException::new("Cannot redo in the current state."));
        }
        let saved = self.in_undo_or_redo;
        self.in_undo_or_redo = true;
        let index = self.last_executed - 1;
        self.commands[index].redo(target);
        self.in_undo_or_redo = saved;
        self.last_executed -= 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// An action that writes what is done to a shared log, as the test actions of `UndoMgrTests` do.
    struct LogAction {
        log: Arc<Mutex<String>>,
        name: String,
        nonpersistent: bool,
    }

    impl LogAction {
        /// Creates the action and logs its execution.
        fn boxed(log: &Arc<Mutex<String>>, name: &str, nonpersistent: bool) -> Box<dyn UndoableAction<()>> {
            let np = if nonpersistent { "non-persistent " } else { "" };
            log.lock().unwrap().push_str(&format!("Executing {np}action '{name}'\n"));
            Box::new(LogAction { log: Arc::clone(log), name: name.to_string(), nonpersistent })
        }
    }

    impl UndoableAction<()> for LogAction {
        fn nonpersistent(&self) -> bool {
            self.nonpersistent
        }
        fn undo(&mut self, _target: &mut ()) {
            self.log.lock().unwrap().push_str(&format!("Undoing   action '{}'\n", self.name));
        }
        fn redo(&mut self, _target: &mut ()) {
            self.log.lock().unwrap().push_str(&format!("Redoing   action '{}'\n", self.name));
        }
    }

    /// The initial state and the first `Undo1` scenario of `UndoMgrTests`.
    #[test]
    fn initial_state_and_undo() {
        let mut m = UndoMgr::new(5);
        assert!(!m.is_dirty() && !m.can_undo() && !m.can_redo() && !m.command_in_progress());
        let log = Arc::new(Mutex::new(String::new()));
        m.begin_command(23, "My first command").unwrap();
        m.record_action(LogAction::boxed(&log, "action1", false)).unwrap();
        m.end_command(23).unwrap();
        assert!(m.is_dirty() && m.can_undo());
        assert_eq!(m.undo_name().unwrap(), "My first command");
        assert!(!m.can_redo());
        m.undo(&mut ()).unwrap();
        assert!(!m.is_dirty() && !m.can_undo() && m.can_redo());
        assert_eq!(m.redo_name().unwrap(), "My first command");
        m.redo(&mut ()).unwrap();
        assert!(m.is_dirty());
        assert_eq!(
            *log.lock().unwrap(),
            "Executing action 'action1'\nUndoing   action 'action1'\nRedoing   action 'action1'\n"
        );
    }

    /// Rollback undoes the actions of the command in progress, last first, and ignores recording while it does.
    #[test]
    fn rollback_and_misuse() {
        let mut m = UndoMgr::new(5);
        let log = Arc::new(Mutex::new(String::new()));
        m.begin_command(1, "c").unwrap();
        m.record_action(LogAction::boxed(&log, "a", false)).unwrap();
        m.record_action(LogAction::boxed(&log, "b", false)).unwrap();
        assert_eq!(m.command_in_progress_name().unwrap(), "c");
        assert!(m.begin_command(2, "d").is_err());
        assert!(m.end_command(9).is_err());
        assert!(m.mark_clean().is_err());
        assert!(m.clear().is_err());
        m.rollback(&mut ()).unwrap();
        assert!(!m.command_in_progress() && !m.is_dirty());
        assert!(m.rollback(&mut ()).is_err());
        assert!(m.record_action(LogAction::boxed(&log, "x", false)).is_err());
        assert!(m.end_command(1).is_err());
        assert!(m.undo(&mut ()).is_err() && m.redo(&mut ()).is_err());
        assert!(m.undo_name().is_err() && m.redo_name().is_err());
        assert!(log.lock().unwrap().ends_with("Undoing   action 'b'\nUndoing   action 'a'\nExecuting action 'x'\n"));
    }

    /// Dirty tracking, the length limit, merging of non-persistent commands and reopening.
    #[test]
    fn dirty_limit_nonpersistent_and_reopen() {
        let mut m = UndoMgr::new(2);
        let log = Arc::new(Mutex::new(String::new()));
        for (i, name) in ["one", "two", "three"].iter().enumerate() {
            let cookie = i32::try_from(i).unwrap();
            m.begin_command(cookie, name).unwrap();
            m.record_action(LogAction::boxed(&log, name, false)).unwrap();
            m.end_command(cookie).unwrap();
        }
        // Only two commands are kept.
        m.undo(&mut ()).unwrap();
        m.undo(&mut ()).unwrap();
        assert!(!m.can_undo());
        m.redo(&mut ()).unwrap();
        m.redo(&mut ()).unwrap();
        m.mark_clean().unwrap();
        assert!(!m.is_dirty());
        m.mark_dirty().unwrap();
        assert!(m.is_dirty());
        m.mark_clean().unwrap();
        m.undo(&mut ()).unwrap();
        assert!(m.is_dirty());
        m.redo(&mut ()).unwrap();
        assert!(!m.is_dirty());

        // A non-persistent command is folded into the previous one and does not change the dirty state.
        m.begin_command(10, "select").unwrap();
        m.record_action(LogAction::boxed(&log, "sel", true)).unwrap();
        m.end_command(10).unwrap();
        assert!(!m.is_dirty());
        assert_eq!(m.undo_name().unwrap(), "three");

        // Reopening merges into the last command and takes the new name.
        m.reopen_last_command(11, Some("three again")).unwrap();
        m.record_action(LogAction::boxed(&log, "more", false)).unwrap();
        m.end_command(11).unwrap();
        assert_eq!(m.undo_name().unwrap(), "three again");
        log.lock().unwrap().clear();
        m.undo(&mut ()).unwrap();
        assert_eq!(*log.lock().unwrap(), "Undoing   action 'more'\nUndoing   action 'sel'\nUndoing   action 'three'\n");
    }

    /// Regression (G2 I5): after the list was truncated and every command undone, `mark_clean` marks nothing
    /// (an error, as the C# index exception), so redoing a command afterwards leaves the document dirty.
    #[test]
    fn mark_clean_with_everything_undone_leaves_document_dirty() {
        let mut m = UndoMgr::new(2);
        let log = Arc::new(Mutex::new(String::new()));
        for (i, name) in ["one", "two", "three"].iter().enumerate() {
            let cookie = i32::try_from(i).unwrap();
            m.begin_command(cookie, name).unwrap();
            m.record_action(LogAction::boxed(&log, name, false)).unwrap();
            m.end_command(cookie).unwrap();
        }
        m.undo(&mut ()).unwrap();
        m.undo(&mut ()).unwrap();
        assert!(m.mark_clean().is_err());
        m.redo(&mut ()).unwrap();
        assert!(m.is_dirty());
    }
}
