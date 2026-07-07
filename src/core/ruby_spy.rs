#[cfg(windows)]
use anyhow::format_err;
use anyhow::{Context, Error, Result};
use spytools::ProcessInfo;

use crate::core::process::{Pid, Process, ProcessRetry};
use crate::core::types::{MemoryCopyError, StackScannerCache, StackTrace};

use super::address_finder::RubyVM;

pub struct RubySpy {
    process: Process,
    vm: super::address_finder::RubyVM,
    on_cpu_only: bool,
    cache: StackScannerCache,
}

impl RubySpy {
    pub fn new(pid: Pid, force_version: Option<String>, on_cpu_only: bool) -> Result<Self> {
        #[cfg(all(windows, target_arch = "x86_64"))]
        if is_wow64_process(pid).context("check wow64 process")? {
            return Err(format_err!(
                "Unable to profile 32-bit Ruby with 64-bit rbspy"
            ));
        }
        let process =
            Process::new_with_retry(pid).context("Failed to find process. Is it running?")?;

        let process_info = ProcessInfo::new::<spytools::process::RubyProcessType>(&process)?;

        let vm = crate::core::address_finder::inspect_ruby_process(
            &process,
            &process_info,
            force_version,
        )
        .context("get ruby VM state")?;

        Ok(Self {
            process,
            vm,
            on_cpu_only,
            cache: StackScannerCache::default(),
        })
    }

    /// Creates a RubySpy object, retrying up to max_retries times.
    ///
    /// Retrying is useful for a few reasons:
    /// a) Sometimes rbenv takes a while to exec the right Ruby binary.
    /// b) Dynamic linking takes a nonzero amount of time, so even after the right Ruby binary is
    ///    exec'd we still need to wait for the right memory maps to be in place
    /// c) On Mac, it can take a while between when the process is 'exec'ed and when we can get a
    ///    Mach port for the process, which is how rbspy communicates with it
    pub fn retry_new(
        pid: Pid,
        max_retries: u64,
        force_version: Option<String>,
        on_cpu_only: bool,
    ) -> Result<Self, Error> {
        let mut retries = 0;
        let mut last_live_err: Option<Error> = None;
        loop {
            let err = match Self::new(pid, force_version.clone(), on_cpu_only) {
                Ok(mut process) => {
                    // verify that we can load a stack trace before returning success
                    match process.get_stack_trace(false) {
                        Ok(_) => return Ok(process),
                        Err(err) => err,
                    }
                }
                Err(err) => err,
            };

            let alive = Process::new(pid).and_then(|p| p.exe()).is_ok();
            if !alive {
                if let Some(live_err) = last_live_err.take() {
                    return Err(
                        live_err.context(format!("Process {pid} exited before rbspy could attach"))
                    );
                }
            }

            // If we failed, retry a couple times before returning the last error
            retries += 1;
            if retries >= max_retries {
                return Err(err);
            }
            info!(
                "Failed to connect to process; will retry. Last error: {:#}",
                err
            );
            if alive {
                last_live_err = Some(err);
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    pub fn get_stack_trace(&mut self, lock_process: bool) -> Result<Option<StackTrace>> {
        // First, try OS-specific checks to determine whether the process is on CPU or not.
        // This comes before locking the process because in most operating systems locking
        // will stop the process and interfere with the on-CPU check.
        if self.on_cpu_only && !self.is_on_cpu()? {
            return Ok(None);
        }
        match self.get_trace_from_current_thread(lock_process) {
            Ok(Some(mut trace)) => {
                trace.pid = Some(self.process.pid);
                Ok(Some(trace))
            }
            Ok(None) => Ok(None),
            Err(e) => {
                if self.process.exe().is_err() {
                    return Err(MemoryCopyError::ProcessEnded.into());
                }
                Err(e)
            }
        }
    }

    fn get_trace_from_current_thread(&mut self, lock_process: bool) -> Result<Option<StackTrace>> {
        let _lock;
        if lock_process {
            _lock = self
                .process
                .lock()
                .context("locking process during stack trace retrieval")?;
        }

        (self.vm.ruby_version.get_stack_trace_fn)(
            self.vm.current_thread_addr_location,
            self.vm.ruby_vm_addr_location,
            self.vm.global_symbols_addr_location,
            &self.process,
            self.process.pid,
            self.on_cpu_only,
            &mut self.cache,
        )
    }

    fn is_on_cpu(&self) -> Result<bool> {
        if self
            .process
            .threads()?
            .iter()
            .any(|thread| thread.active().unwrap_or(false))
        {
            return Ok(true);
        }

        Ok(false)
    }

    pub fn inspect(&self) -> &RubyVM {
        &self.vm
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn is_wow64_process(pid: Pid) -> Result<bool> {
    use winapi::shared::minwindef::{BOOL, FALSE, PBOOL};
    use winapi::um::handleapi::CloseHandle;
    use winapi::um::processthreadsapi::OpenProcess;
    use winapi::um::winnt::PROCESS_QUERY_INFORMATION;
    use winapi::um::wow64apiset::IsWow64Process;

    let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION, FALSE, pid) };

    if handle.is_null() {
        return Err(format_err!(
            "Unable to fetch process handle for process {}",
            pid
        ));
    }

    let mut is_wow64: BOOL = 0;
    let succeeded = unsafe { IsWow64Process(handle, &mut is_wow64 as PBOOL) };
    unsafe { CloseHandle(handle) };

    if succeeded == FALSE {
        return Err(format_err!("Could not determine process bitness! {}", pid));
    }

    Ok(is_wow64 != 0)
}

#[cfg(test)]
mod tests {
    use crate::core::process::tests::RubyScript;
    #[cfg(any(unix, windows))]
    use crate::core::process::Pid;
    use crate::core::ruby_spy::RubySpy;
    #[cfg(target_os = "macos")]
    use std::process::Command;

    #[test]
    #[cfg(all(windows, target_arch = "x86_64"))]
    fn test_is_wow64_process() {
        let programs = vec![
            "C:\\Program Files (x86)\\Internet Explorer\\iexplore.exe",
            "C:\\Program Files\\Internet Explorer\\iexplore.exe",
        ];

        let results: Vec<bool> = programs
            .iter()
            .map(|path| {
                let mut cmd = std::process::Command::new(path)
                    .spawn()
                    .expect("iexplore failed to start");

                let is_wow64 = crate::core::ruby_spy::is_wow64_process(cmd.id()).unwrap();
                cmd.kill().expect("couldn't clean up test process");
                is_wow64
            })
            .collect();

        assert_eq!(results, vec![true, false]);
    }

    #[test]
    fn test_initialize_with_nonexistent_process() {
        assert!(
            RubySpy::new(65535, None, false).is_err(),
            "Expected error because process probably doesn't exist"
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn test_initialize_with_disallowed_process() {
        assert!(
            RubySpy::new(1, None, false).is_err(),
            "Expected error because we shouldn't be allowed to profile the init process"
        );
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn test_get_disallowed_process() {
        // getting the ruby version isn't allowed on Mac if the process isn't running as root
        let mut process = Command::new("/usr/bin/ruby").spawn().unwrap();
        let pid = process.id() as Pid;

        assert!(
            RubySpy::new(pid, None, false).is_err(),
            "Expected error because we shouldn't be allowed to profile system processes"
        );

        process.kill().expect("couldn't clean up test process");
        process.wait().expect("couldn't reap test process");
    }

    #[test]
    fn test_get_trace_on_cpu() {
        #[cfg(target_os = "macos")]
        if !nix::unistd::Uid::effective().is_root() {
            println!("Skipping test because we're not running as root");
            return;
        }

        let cmd = RubyScript::new("./ci/ruby-programs/infinite_on_cpu.rb");
        let pid = cmd.id() as Pid;
        let mut spy = RubySpy::retry_new(pid, 100, None, false).expect("couldn't initialize spy");
        let trace = spy
            .get_stack_trace(false)
            .expect("couldn't get stack trace")
            .expect("expected a trace");
        assert_eq!(
            trace.on_cpu, None,
            "on-CPU state wasn't checked, so it should be unknown"
        );

        let spinner = RubyScript::new("./ci/ruby-programs/infinite_spin.rb");
        let pid = spinner.id() as Pid;
        let mut spy = RubySpy::retry_new(pid, 100, None, true).expect("couldn't initialize spy");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let trace = loop {
            if let Some(trace) = spy.get_stack_trace(true).expect("couldn't get stack trace") {
                break trace;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "never got an on-CPU trace from a spinning process"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert_eq!(trace.on_cpu, Some(true));
    }

    #[test]
    fn test_get_trace_off_cpu() {
        #[cfg(target_os = "macos")]
        if !nix::unistd::Uid::effective().is_root() {
            println!("Skipping test because we're not running as root");
            return;
        }

        let coordination_dir = tempfile::tempdir().unwrap();
        let coordination_dir_name = coordination_dir.path().to_str().unwrap();
        let coordination_file_path = format!("{}/ready", coordination_dir_name);
        let cp = std::path::Path::new(&coordination_file_path);
        assert!(!cp.exists());

        let cmd = RubyScript::new_with_args(
            "./ci/ruby-programs/infinite_off_cpu.rb",
            std::slice::from_ref(&coordination_file_path),
        );
        let pid = cmd.id() as Pid;

        loop {
            if cp.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        let mut spy = RubySpy::retry_new(pid, 100, None, true).expect("couldn't initialize spy");

        // The script creates the ready file just before it calls `sleep`, so its main thread can
        // still be runnable for a while after we see the file if it gets preempted on a busy
        // machine. Sample until it settles into `sleep`.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let trace = spy
                .get_stack_trace(false)
                .expect("couldn't get stack trace");
            if trace.is_none() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "expected no trace from a sleeping process, got {:?}",
                trace
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    #[test]
    fn test_get_trace_line_numbers() {
        #[cfg(target_os = "macos")]
        if !nix::unistd::Uid::effective().is_root() {
            println!("Skipping test because we're not running as root");
            return;
        }

        let mut cmd = RubyScript::new("./ci/ruby-programs/line_numbers.rb");
        let mut spy =
            RubySpy::retry_new(cmd.id(), 100, None, false).expect("couldn't initialize spy");

        let mut lines = std::collections::BTreeMap::<usize, usize>::new();
        for _ in 0..200 {
            if let Ok(Some(trace)) = spy.get_stack_trace(true) {
                let lineno = trace.trace.iter().find_map(|frame| {
                    (frame.name.ends_with("work")
                        && frame.relative_path.ends_with("line_numbers.rb"))
                    .then_some(frame.lineno)
                    .flatten()
                });
                if let Some(lineno) = lineno {
                    *lines.entry(lineno).or_default() += 1;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        cmd.kill().expect("couldn't clean up test process");

        println!("samples of `work` by line: {lines:?}");
        let total: usize = lines.values().sum();
        let in_loops: usize = [3, 4, 7, 8].iter().filter_map(|l| lines.get(l)).sum();
        assert!(total >= 100, "too few samples of `work`: {lines:?}");
        assert!(
            in_loops * 10 >= total * 9,
            "expected most samples on lines 3, 4, 7, and 8: {lines:?}"
        );
    }

    #[test]
    fn test_get_trace_in_method_with_svar() {
        #[cfg(target_os = "macos")]
        if !nix::unistd::Uid::effective().is_root() {
            println!("Skipping test because we're not running as root");
            return;
        }

        // `matcher` uses =~, so its env holds an svar instead of a bare method entry
        let mut cmd = RubyScript::new("./ci/ruby-programs/svar.rb");
        let mut spy =
            RubySpy::retry_new(cmd.id(), 100, None, false).expect("couldn't initialize spy");

        let has_matcher = |trace: &crate::core::types::StackTrace| {
            trace
                .trace
                .iter()
                .any(|frame| frame.name.ends_with("matcher"))
        };

        // Wait out ruby's startup (e.g. rubygems), which can take a good share of the samples
        let started = std::time::Instant::now();
        while !matches!(spy.get_stack_trace(true), Ok(Some(ref trace)) if has_matcher(trace)) {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(10),
                "`matcher` never started running"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        let (mut ok, mut in_matcher, mut errors) = (0, 0, vec![]);
        for _ in 0..200 {
            match spy.get_stack_trace(true) {
                Ok(Some(trace)) => {
                    ok += 1;
                    if has_matcher(&trace) {
                        in_matcher += 1;
                    }
                }
                Ok(None) => {}
                Err(e) => errors.push(format!("{e:#}")),
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        cmd.kill().expect("couldn't clean up test process");

        errors.dedup();
        println!("{ok} traces, {in_matcher} in `matcher`, errors: {errors:?}");
        assert!(ok >= 160, "too many failed samples: {errors:?}");
        assert!(
            in_matcher * 10 >= ok * 9,
            "expected most samples in `matcher`: {in_matcher}/{ok}"
        );
    }

    #[test]
    fn test_get_trace_when_process_has_exited() {
        #[cfg(target_os = "macos")]
        if !nix::unistd::Uid::effective().is_root() {
            println!("Skipping test because we're not running as root");
            return;
        }

        let mut cmd = RubyScript::new("./ci/ruby-programs/infinite_on_cpu.rb");
        let mut getter = RubySpy::retry_new(cmd.id(), 100, None, false).unwrap();

        cmd.kill().expect("couldn't clean up test process");

        let mut i = 0;
        loop {
            if let Err(e) = getter.get_stack_trace(false) {
                if let Some(crate::core::types::MemoryCopyError::ProcessEnded) = e.downcast_ref() {
                    // This is the expected error
                    return;
                }
            };
            std::thread::sleep(std::time::Duration::from_millis(100));
            i += 1;
            if i > 50 {
                panic!("Didn't get ProcessEnded in a reasonable amount of time");
            }
        }
    }
}
