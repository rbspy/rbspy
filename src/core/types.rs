/// Core types used throughout rbspy: StackFrame and StackTrace
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt;
use std::time::SystemTime;

use anyhow::{Error, Result};
use clap::ValueEnum;
use remoteprocess::Pid;
use thiserror::Error;

use crate::core::process::Process;
use crate::ui::*;

#[derive(Debug, PartialEq, Eq, Hash, Clone, Serialize, Deserialize)]
pub(crate) struct Header {
    pub sample_rate: Option<u32>,
    pub rbspy_version: Option<String>,
    pub start_time: Option<SystemTime>,
}

#[derive(Debug, PartialEq, Eq, Hash, Clone, Serialize, Deserialize)]
pub struct StackFrame {
    pub name: String,
    pub relative_path: String,
    pub absolute_path: Option<String>,
    pub lineno: Option<usize>,
}

#[derive(Debug, PartialEq, Eq, Hash, Clone, Serialize, Deserialize)]
pub struct StackTrace {
    pub trace: Vec<StackFrame>,
    pub pid: Option<Pid>,
    pub thread_id: Option<usize>,
    pub time: Option<SystemTime>,
    pub on_cpu: Option<bool>,
}

pub type StackTraceFn = fn(
    usize,
    usize,
    Option<usize>,
    &Process,
    Pid,
    bool,
    &mut StackScannerCache,
) -> Result<Option<StackTrace>>;

pub type IsMaybeThreadFn = fn(usize, usize, &Process, &[proc_maps::MapRange]) -> bool;

pub type GetExecutionContextFn =
    fn(usize, usize, &Process, &mut StackScannerCache) -> Result<usize>;

#[derive(Debug, Default)]
pub struct StackScannerCache {
    // Address of the word inside the main ractor struct that holds the pointer to the current
    // execution context (ruby 3+). The word's address is stable, but the pointer stored in it
    // changes as the target switches threads, so it must be re-read on every sample.
    ec_pointer_slot: Option<usize>,
    // Resolved C function names, keyed by (method, method id). Only names with a permanent
    // class path are cached.
    cfunc_names: HashMap<(MethodKey, usize), String>,
    // Resolved class paths, keyed by method. Used on ruby 3.3+, where every method
    // frame's name is prefixed with the owning class's path.
    classpaths: HashMap<MethodKey, ClassPath>,
    // Fully resolved frame details, keyed by (iseq address, method). On a cache hit only the
    // line number has to be re-resolved.
    frames: HashMap<(usize, MethodKey), CachedFrameInfo>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MethodKey {
    pub entry: usize,
    pub definition: usize,
    pub defined_class: usize,
}

#[derive(Debug, Clone)]
pub struct ClassPath {
    pub name: String,
    pub singleton: bool,
    pub permanent: bool,
}

impl ClassPath {
    pub fn unqualified() -> Self {
        Self {
            name: String::new(),
            singleton: false,
            permanent: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CachedFrameInfo {
    pub name: String,
    pub relative_path: String,
    pub absolute_path: Option<String>,
    pub body_ptr: usize,
    pub fingerprint: IseqFingerprint,
}

/// Distinguishes an iseq from an earlier one that lived at the same address. Ruby often recycles
/// an iseq's body and path object along with it, so the pointers aren't enough on their own. The
/// other fields describe the code itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IseqFingerprint {
    pub label_ptr: usize,
    pub pathobj_ptr: usize,
    pub iseq_size: u32,
    // Start line, start column, end line, end column
    pub code_range: [i32; 4],
}

impl StackScannerCache {
    const MAX_ENTRIES_PER_CACHE: usize = 100_000;

    pub fn ec_pointer_slot(&self) -> Option<usize> {
        self.ec_pointer_slot
    }

    pub fn set_ec_pointer_slot(&mut self, slot: usize) {
        self.ec_pointer_slot = Some(slot);
    }

    pub fn clear_ec_pointer_slot(&mut self) {
        self.ec_pointer_slot = None;
    }

    pub fn cfunc_name(&self, key: &(MethodKey, usize)) -> Option<String> {
        self.cfunc_names.get(key).cloned()
    }

    pub fn store_cfunc_name(&mut self, key: (MethodKey, usize), name: &str) {
        if self.cfunc_names.len() < Self::MAX_ENTRIES_PER_CACHE {
            self.cfunc_names.insert(key, name.to_string());
        }
    }

    pub fn classpath(&self, key: &MethodKey) -> Option<ClassPath> {
        self.classpaths.get(key).cloned()
    }

    pub fn store_classpath(&mut self, key: MethodKey, classpath: &ClassPath) {
        if classpath.permanent && self.classpaths.len() < Self::MAX_ENTRIES_PER_CACHE {
            self.classpaths.insert(key, classpath.clone());
        }
    }

    pub fn frame(&self, key: &(usize, MethodKey)) -> Option<CachedFrameInfo> {
        self.frames.get(key).cloned()
    }

    pub fn store_frame(&mut self, key: (usize, MethodKey), info: CachedFrameInfo) {
        if self.frames.len() < Self::MAX_ENTRIES_PER_CACHE {
            self.frames.insert(key, info);
        }
    }
}

#[derive(Error, Debug)]
pub enum MemoryCopyError {
    #[error("Process isn't running")]
    ProcessEnded,
    #[error("Copy error: {}", _0)]
    Message(String),
}

impl StackFrame {
    pub fn path(&self) -> &str {
        match self.absolute_path {
            Some(ref p) => p.as_ref(),
            None => self.relative_path.as_ref(),
        }
    }

    // we use this stack frame when there's a C function that we don't recognize in the stack. This
    // would be a constant but it has strings in it so it can't be.
    pub fn unknown_c_function() -> StackFrame {
        StackFrame {
            name: "(unknown) [c function]".to_string(),
            relative_path: "(unknown)".to_string(),
            absolute_path: None,
            lineno: None,
        }
    }
}

impl fmt::Display for StackFrame {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let lineno = match self.lineno {
            Some(lineno) => format!(":{}", lineno),
            None => "".to_string(),
        };
        write!(f, "{} - {}{}", self.name, self.path(), lineno)
    }
}

impl Ord for StackFrame {
    fn cmp(&self, other: &StackFrame) -> Ordering {
        self.path()
            .cmp(other.path())
            .then(self.name.cmp(&other.name))
            .then(self.lineno.cmp(&other.lineno))
    }
}

impl PartialOrd for StackFrame {
    fn partial_cmp(&self, other: &StackFrame) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl StackTrace {
    pub fn new_empty() -> StackTrace {
        StackTrace {
            pid: None,
            trace: Vec::new(),
            thread_id: None,
            time: None,
            on_cpu: None,
        }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, StackFrame> {
        self.trace.iter()
    }
}

impl fmt::Display for StackTrace {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let frames: Vec<String> = self.iter().rev().map(|s| s.to_string()).collect();
        write!(f, "{}", frames.join("\n"))
    }
}

/// File formats into which rbspy can convert its recorded traces

// The values of this enum get translated directly to command line arguments. Make them
// lowercase so that we don't have camelcase command line arguments
#[derive(ValueEnum, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
#[allow(non_camel_case_types)]
pub enum OutputFormat {
    flamegraph,
    collapsed,
    callgrind,
    speedscope,
    pprof,
    summary,
    summary_by_line,
}

impl OutputFormat {
    pub fn outputter(self, flame_min_width: f64) -> Box<dyn output::Outputter> {
        match self {
            OutputFormat::flamegraph => Box::new(output::Flamegraph::new(flame_min_width)),
            OutputFormat::collapsed => Box::new(output::Collapsed::default()),
            OutputFormat::callgrind => Box::new(output::Callgrind(callgrind::Stats::new())),
            OutputFormat::speedscope => Box::new(output::Speedscope(speedscope::Stats::new())),
            OutputFormat::pprof => Box::new(output::Pprof(pprof::Stats::new())),
            OutputFormat::summary => Box::new(output::Summary(summary::Stats::new())),
            OutputFormat::summary_by_line => Box::new(output::SummaryLine(summary::Stats::new())),
        }
    }

    pub fn extension(&self) -> String {
        match *self {
            OutputFormat::flamegraph => "flamegraph.svg",
            OutputFormat::collapsed => "collapsed.txt",
            OutputFormat::callgrind => "callgrind.txt",
            OutputFormat::speedscope => "speedscope.json",
            OutputFormat::pprof => "profile.pb.gz",
            OutputFormat::summary => "summary.txt",
            OutputFormat::summary_by_line => "summary_by_line.txt",
        }
        .to_string()
    }

    pub fn possible_values() -> impl Iterator<Item = clap::builder::PossibleValue> {
        Self::value_variants()
            .iter()
            .filter_map(ValueEnum::to_possible_value)
    }
}

impl std::str::FromStr for OutputFormat {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "flamegraph" => Ok(OutputFormat::flamegraph),
            "collapsed" => Ok(OutputFormat::collapsed),
            "callgrind" => Ok(OutputFormat::callgrind),
            "speedscope" => Ok(OutputFormat::speedscope),
            "pprof" => Ok(OutputFormat::pprof),
            "summary" => Ok(OutputFormat::summary),
            "summary-by-line" => Ok(OutputFormat::summary_by_line),
            _ => Err(anyhow::format_err!("Unknown output format: {}", s)),
        }
    }
}
