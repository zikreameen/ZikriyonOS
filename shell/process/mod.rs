//! Fixed-capacity child-process registry and launcher for ZikriyonOS.
//!
//! PID 1 is the trusted parent. ZDS may later accept a local-socket peer only when
//! its kernel-reported PID is present in this registry. A PID supplied in a message
//! is never trusted. The launcher is single-threaded and uses fork/execve/wait4.

use crate::sys;

pub const MAX_MANAGED_PROCESSES: usize = 16;
/// Reserved PID 1 process identity for the future standalone physical input service.
/// This identity must never be admitted as an ordinary ZDS application client.
pub const PROCESS_APP_ID_INPUT_SERVICE: u16 = 0x0100;
pub const PROCESS_APP_ID_FILES: u16 = 0x0201;
pub const PROCESS_APP_ID_SETTINGS: u16 = 0x0202;
const WNOHANG: i32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessRecord {
    pub pid: i32,
    pub app_id: u16,
    pub generation: u32,
}

impl ProcessRecord {
    pub const EMPTY: Self = Self { pid: 0, app_id: 0, generation: 0 };
    pub const fn is_valid(self) -> bool {
        self.pid > 1 && self.app_id != 0 && self.generation != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessError {
    InvalidExecutable,
    InvalidArgumentVector,
    InvalidEnvironmentVector,
    Capacity,
    ForkFailed(isize),
    DuplicateProcess,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessExit {
    pub pid: i32,
    pub app_id: u16,
    pub generation: u32,
    /// Raw wait(2) status word; callers can decode normal exit or signal status.
    pub status: i32,
}

pub struct ProcessRegistry {
    entries: [ProcessRecord; MAX_MANAGED_PROCESSES],
    generation: u32,
    len: usize,
}

impl ProcessRegistry {
    pub const fn new() -> Self {
        Self { entries: [ProcessRecord::EMPTY; MAX_MANAGED_PROCESSES], generation: 1, len: 0 }
    }

    pub const fn len(&self) -> usize { self.len }
    pub const fn is_full(&self) -> bool { self.len == MAX_MANAGED_PROCESSES }

    pub fn record_at(&self, index: usize) -> Option<ProcessRecord> {
        self.entries.get(index).copied().filter(|entry| entry.is_valid())
    }

    pub fn register(&mut self, pid: i32, app_id: u16) -> Result<ProcessRecord, ProcessError> {
        if pid <= 1 || app_id == 0 { return Err(ProcessError::InvalidExecutable); }
        if self.entries.iter().any(|entry| entry.is_valid() && entry.pid == pid) {
            return Err(ProcessError::DuplicateProcess);
        }
        let Some(slot) = self.entries.iter().position(|entry| !entry.is_valid()) else {
            return Err(ProcessError::Capacity);
        };
        // Process generations become ZDS client identities. Never reuse one
        // while an older process with that generation is still registered.
        let mut generation = self.generation;
        let mut attempts = 0usize;
        loop {
            generation = generation.wrapping_add(1);
            if generation == 0 { generation = 1; }
            if !self.entries.iter().any(|entry| entry.is_valid() && entry.generation == generation) {
                break;
            }
            attempts += 1;
            if attempts > MAX_MANAGED_PROCESSES {
                return Err(ProcessError::Capacity);
            }
        }
        self.generation = generation;
        let record = ProcessRecord { pid, app_id, generation };
        self.entries[slot] = record;
        self.len += 1;
        Ok(record)
    }

    pub fn lookup(&self, pid: i32) -> Option<ProcessRecord> {
        self.entries.iter().copied().find(|entry| entry.is_valid() && entry.pid == pid)
    }

    pub fn contains_pid(&self, pid: i32) -> bool { self.lookup(pid).is_some() }

    pub fn remove(&mut self, pid: i32) -> Option<ProcessRecord> {
        let slot = self.entries.iter().position(|entry| entry.is_valid() && entry.pid == pid)?;
        let record = self.entries[slot];
        self.entries[slot] = ProcessRecord::EMPTY;
        self.len -= 1;
        Some(record)
    }
}

pub struct ProcessManager {
    registry: ProcessRegistry,
}

impl ProcessManager {
    pub const fn new() -> Self { Self { registry: ProcessRegistry::new() } }

    pub fn is_managed_pid(&self, pid: i32) -> bool { self.registry.contains_pid(pid) }

    pub fn lookup_pid(&self, pid: i32) -> Option<ProcessRecord> { self.registry.lookup(pid) }

    pub fn registry(&self) -> &ProcessRegistry { &self.registry }

    pub const fn active_count(&self) -> usize { self.registry.len() }

    /// Spawn a registered app as a separate process. Argument and environment
    /// entries are static, NUL-terminated byte strings; pointer arrays are built
    /// on the current stack and remain valid across fork/exec in the child.
    pub unsafe fn spawn(
        &mut self,
        app_id: u16,
        path: &'static [u8],
        argv: &'static [&'static [u8]],
        envp: &'static [&'static [u8]],
    ) -> Result<i32, ProcessError> {
        const MAX_ARGS: usize = 8;
        if app_id == 0 || path.is_empty() || path.len() > 256
            || *path.last().unwrap_or(&1) != 0 || path[..path.len() - 1].contains(&0)
        {
            return Err(ProcessError::InvalidExecutable);
        }
        if argv.is_empty() || argv.len() >= MAX_ARGS
            || argv.iter().any(|arg| arg.is_empty() || arg.last() != Some(&0) || arg[..arg.len().saturating_sub(1)].contains(&0))
        {
            return Err(ProcessError::InvalidArgumentVector);
        }
        if envp.len() >= MAX_ARGS
            || envp.iter().any(|entry| entry.is_empty() || entry.last() != Some(&0) || entry[..entry.len().saturating_sub(1)].contains(&0))
        {
            return Err(ProcessError::InvalidEnvironmentVector);
        }
        if self.registry.is_full() { return Err(ProcessError::Capacity); }

        let mut argv_ptrs = [core::ptr::null(); MAX_ARGS];
        let mut envp_ptrs = [core::ptr::null(); MAX_ARGS];
        for (index, arg) in argv.iter().enumerate() {
            argv_ptrs[index] = arg.as_ptr();
        }
        for (index, entry) in envp.iter().enumerate() {
            envp_ptrs[index] = entry.as_ptr();
        }

        let pid = sys::fork();
        if pid < 0 { return Err(ProcessError::ForkFailed(pid)); }
        if pid == 0 {
            // Keep stdio, but do not leak PID 1's framebuffer, input, mount or
            // listening-socket descriptors into an independently exec'd app.
            let _ = sys::close_range(3, u32::MAX, 0);
            let _ = sys::execve(path.as_ptr(), argv_ptrs.as_ptr(), envp_ptrs.as_ptr());
            sys::exit_group(127);
        }
        let child_pid = pid as i32;
        match self.registry.register(child_pid, app_id) {
            Ok(_) => Ok(child_pid),
            Err(error) => {
                let _ = sys::kill(child_pid as isize, 9);
                let mut ignored_status = 0i32;
                let _ = sys::wait4(child_pid as isize, &mut ignored_status, 0);
                Err(error)
            }
        }
    }

    /// Stop every managed child with the requested app identity and reap it
    /// synchronously. Used when a GUI session shuts down its private services.
    pub unsafe fn terminate_app(&mut self, app_id: u16, signal: i32) -> usize {
        if app_id == 0 { return 0; }
        let mut terminated = 0usize;
        let mut index = 0usize;
        while index < MAX_MANAGED_PROCESSES {
            let Some(record) = self.registry.record_at(index) else {
                index += 1;
                continue;
            };
            if record.app_id != app_id {
                index += 1;
                continue;
            }
            let _ = sys::kill(record.pid as isize, signal);
            let mut status = 0i32;
            loop {
                let waited = sys::wait4(record.pid as isize, &mut status, 0);
                if waited == record.pid as isize {
                    let _ = self.registry.remove(record.pid);
                    terminated += 1;
                    break;
                }
                if waited != -4 { break; } // retry only EINTR
            }
            index += 1;
        }
        terminated
    }

    /// Reap exited managed children without blocking. Stops when out is full.
    pub unsafe fn reap_exited(&mut self, out: &mut [ProcessExit]) -> usize {
        let mut count = 0usize;
        let mut index = 0usize;
        while count < out.len() && index < MAX_MANAGED_PROCESSES {
            let Some(record) = self.registry.record_at(index) else {
                index += 1;
                continue;
            };
            let mut status = 0i32;
            let pid = sys::wait4(record.pid as isize, &mut status, WNOHANG);
            if pid == record.pid as isize {
                if let Some(removed) = self.registry.remove(record.pid) {
                    out[count] = ProcessExit {
                        pid: removed.pid, app_id: removed.app_id,
                        generation: removed.generation, status,
                    };
                    count += 1;
                }
            } else {
                index += 1;
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_authenticates_only_registered_child_pids() {
        let mut registry = ProcessRegistry::new();
        let first = registry.register(42, 7).unwrap();
        assert!(registry.contains_pid(42));
        assert_eq!(registry.lookup(42), Some(first));
        assert!(!registry.contains_pid(43));
        assert_eq!(registry.remove(42), Some(first));
        assert!(!registry.contains_pid(42));
        assert_eq!(registry.len(), 0);
    }

    #[test]
    fn registry_rejects_invalid_duplicate_and_over_capacity_processes() {
        let mut registry = ProcessRegistry::new();
        assert_eq!(registry.register(1, 1), Err(ProcessError::InvalidExecutable));
        assert_eq!(registry.register(42, 0), Err(ProcessError::InvalidExecutable));
        assert!(registry.register(42, 1).is_ok());
        assert_eq!(registry.register(42, 2), Err(ProcessError::DuplicateProcess));
        for index in 0..(MAX_MANAGED_PROCESSES - 1) {
            assert!(registry.register(100 + index as i32, index as u16 + 1).is_ok());
        }
        assert!(registry.is_full());
        assert_eq!(registry.register(999, 99), Err(ProcessError::Capacity));
    }

    #[test]
    fn generation_wrap_skips_values_still_owned_by_live_processes() {
        let mut registry = ProcessRegistry::new();
        registry.generation = u32::MAX - 1;

        let last = registry.register(80, 3).unwrap();
        assert_eq!(last.generation, u32::MAX);
        let wrapped = registry.register(81, 3).unwrap();
        assert_eq!(wrapped.generation, 1);

        registry.generation = u32::MAX;
        let next = registry.register(82, 3).unwrap();
        assert_eq!(next.generation, 2);
        assert_ne!(next.generation, wrapped.generation);
    }

    #[test]
    fn removed_pid_can_be_reused_only_with_a_new_generation() {
        let mut registry = ProcessRegistry::new();
        let first = registry.register(77, 3).unwrap();
        assert!(registry.remove(77).is_some());
        let second = registry.register(77, 3).unwrap();
        assert_ne!(first.generation, second.generation);
    }
}
