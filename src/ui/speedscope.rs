use std::collections::HashMap;
use std::io::Write;
use std::time::SystemTime;

use crate::core::process::Pid;
use crate::core::types::{StackFrame, StackTrace};

use anyhow::Result;

/*
 * This file contains code to export rbspy profiles for use in https://speedscope.app
 *
 * The TypeScript definitions that define this file format can be found here:
 * https://github.com/jlfwong/speedscope/blob/9d13d9/src/lib/file-format-spec.ts
 *
 * From the TypeScript definition, a JSON schema is generated. The latest
 * schema can be found here: https://speedscope.app/file-format-schema.json
 *
 * This JSON schema conveniently allows to generate type bindings for generating JSON.
 * You can use https://app.quicktype.io/ to generate serde_json Rust bindings for the
 * given JSON schema.
 *
 * There are multiple variants of the file format. The variant we're going to generate
 * is the "type: sampled" profile, since it most closely maps to rbspy's data recording
 * structure.
 */

#[derive(Debug, Serialize, Deserialize)]
struct SpeedscopeFile {
    #[serde(rename = "$schema")]
    schema: String,
    profiles: Vec<Profile>,
    shared: Shared,

    #[serde(rename = "activeProfileIndex")]
    active_profile_index: Option<f64>,

    exporter: Option<String>,

    name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Profile {
    #[serde(rename = "type")]
    profile_type: ProfileType,

    name: String,
    unit: ValueUnit,

    #[serde(rename = "startValue")]
    start_value: f64,

    #[serde(rename = "endValue")]
    end_value: f64,

    samples: Vec<Vec<usize>>,
    weights: Vec<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Shared {
    frames: Vec<Frame>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Frame {
    name: String,
    file: Option<String>,
    line: Option<usize>,
    col: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize)]
enum ProfileType {
    #[serde(rename = "evented")]
    Evented,
    #[serde(rename = "sampled")]
    Sampled,
}

#[derive(Debug, Serialize, Deserialize)]
enum ValueUnit {
    #[serde(rename = "bytes")]
    Bytes,
    #[serde(rename = "microseconds")]
    Microseconds,
    #[serde(rename = "milliseconds")]
    Milliseconds,
    #[serde(rename = "nanoseconds")]
    Nanoseconds,
    #[serde(rename = "none")]
    None,
    #[serde(rename = "seconds")]
    Seconds,
}

impl SpeedscopeFile {
    pub fn new(
        processes: &HashMap<Option<Pid>, ProcessSamples>,
        frames: Vec<Frame>,
    ) -> SpeedscopeFile {
        SpeedscopeFile {
            // This is always the same
            schema: "https://www.speedscope.app/file-format-schema.json".to_string(),

            active_profile_index: None,

            name: Some("rbspy profile".to_string()),

            exporter: Some(format!("rbspy@{}", env!("CARGO_PKG_VERSION"))),

            profiles: processes
                .iter()
                .map(|(option_pid, process)| Profile {
                    profile_type: ProfileType::Sampled,

                    name: option_pid.map_or("rbspy profile".to_string(), |pid| {
                        format!("rbspy profile - pid {}", pid)
                    }),

                    unit: ValueUnit::Seconds,

                    start_value: 0.0,
                    end_value: process.weights.iter().sum(),

                    samples: process.samples.clone(),
                    weights: process.weights.clone(),
                })
                .collect(),

            shared: Shared { frames },
        }
    }
}

impl Frame {
    pub fn new(stack_frame: &StackFrame) -> Frame {
        Frame {
            name: stack_frame.name.clone(),
            file: Some(stack_frame.relative_path.clone()),
            line: stack_frame.lineno,
            col: None,
        }
    }
}

#[derive(Default)]
struct ProcessSamples {
    samples: Vec<Vec<usize>>,
    weights: Vec<f64>,
    prev_time: Option<SystemTime>,
}

#[derive(Default)]
pub struct Stats {
    processes: HashMap<Option<Pid>, ProcessSamples>,
    frames: Vec<Frame>,
    frame_to_index: HashMap<StackFrame, usize>,
}

impl Stats {
    pub fn new() -> Stats {
        Default::default()
    }

    pub fn record(&mut self, stack: &StackTrace) -> Result<()> {
        let mut frame_indices: Vec<usize> = stack
            .trace
            .iter()
            .map(|frame| {
                let frames = &mut self.frames;
                *self.frame_to_index.entry(frame.clone()).or_insert_with(|| {
                    let len = frames.len();
                    frames.push(Frame::new(frame));
                    len
                })
            })
            .collect();
        frame_indices.reverse();

        let process = self.processes.entry(stack.pid).or_default();
        let weight = match (stack.time, process.prev_time) {
            (Some(time), Some(prev)) => time.duration_since(prev)?.as_secs_f64(),
            // The first timestamp in this process has no preceding interval.
            (Some(_), None) => 0.0,
            // Old profiles without timestamps use one unit per sample.
            (None, _) => 1.0,
        };
        if stack.time.is_some() {
            process.prev_time = stack.time;
        }
        process.samples.push(frame_indices);
        process.weights.push(weight);

        Ok(())
    }

    pub fn write(&self, mut w: &mut dyn Write) -> Result<()> {
        let json =
            serde_json::to_string(&SpeedscopeFile::new(&self.processes, self.frames.clone()))?;
        writeln!(&mut w, "{}", json)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn weights_follow_samples_within_each_process() -> Result<()> {
        let mut stats = Stats::new();
        for (pid, seconds) in [
            (Some(1), Some(1)),
            (Some(2), Some(2)),
            (Some(1), Some(4)),
            (Some(1), Some(5)),
            (Some(2), Some(7)),
            (None, None),
        ] {
            let mut stack = StackTrace::new_empty();
            stack.pid = pid;
            stack.time = seconds.map(|s| SystemTime::UNIX_EPOCH + Duration::from_secs(s));
            stats.record(&stack)?;
        }

        let mut output = Vec::new();
        stats.write(&mut output)?;
        let file: SpeedscopeFile = serde_json::from_slice(&output)?;
        assert_eq!(file.profiles.len(), 3);
        for profile in file.profiles {
            assert_eq!(profile.samples.len(), profile.weights.len());
            let expected = match profile.name.as_str() {
                "rbspy profile - pid 1" => vec![0.0, 3.0, 1.0],
                "rbspy profile - pid 2" => vec![0.0, 5.0],
                "rbspy profile" => vec![1.0],
                _ => panic!("unexpected profile {}", profile.name),
            };
            assert_eq!(profile.weights, expected);
            assert_eq!(profile.end_value, expected.iter().sum::<f64>());
        }
        Ok(())
    }

    // Each process is sampled by its own thread, so traces from different processes can arrive out
    // of order.
    #[test]
    fn tolerates_out_of_order_timestamps_across_processes() -> Result<()> {
        let mut stats = Stats::new();
        for (pid, seconds) in [(1, 10), (2, 7), (1, 12), (2, 11)] {
            let mut stack = StackTrace::new_empty();
            stack.pid = Some(pid);
            stack.time = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds));
            stats.record(&stack)?;
        }

        assert_eq!(stats.processes[&Some(1)].weights, [0.0, 2.0]);
        assert_eq!(stats.processes[&Some(2)].weights, [0.0, 4.0]);
        Ok(())
    }
}
