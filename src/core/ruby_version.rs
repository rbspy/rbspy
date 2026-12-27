/*
 * Ruby version specific code for reading a stack trace out of a Ruby process's memory.
 *
 * Implemented through a series of macros, because there are subtle differences in struct layout
 * between similar Ruby versions (like 2.2.1 vs 2.2.2) that mean it's easiest to compile a
 * different function for every Ruby minor version.
 *
 * Defines a bunch of submodules, one per Ruby version (`ruby_1_9_3`, `ruby_2_2_0`, etc.)
 */

/// Ruby 2.6+ finds an instruction's line table entry through a succinct bitvector,
/// `struct succ_index_table`. The bindings only see it as an opaque type. Its layout and lookup
/// are unchanged from 2.6.0 through 4.0, so they're defined once here.
/// https://github.com/ruby/ruby/blob/v3_4_0/iseq.c#L4194
pub(crate) mod succ_index_table {
    use anyhow::Result;

    use crate::core::process::ProcessMemory;

    pub(crate) const IMMEDIATE_TABLE_SIZE: usize = 54;
    pub(crate) const IMM_PART_LEN: usize = IMMEDIATE_TABLE_SIZE / 9;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(crate) struct SuccDictBlock {
        pub(crate) rank: u32,
        pub(crate) small_block_ranks: u64,
        pub(crate) bits: [u64; 8],
    }

    #[repr(C)]
    pub(crate) struct SuccIndexTable {
        pub(crate) imm_part: [u64; IMM_PART_LEN],
        pub(crate) succ_part: [SuccDictBlock; 0],
    }

    /// Port of succ_index_lookup: the number of line table entries whose position is <= `pos`.
    /// `pos` must be less than the iseq's size to avoid reading past the end of the table.
    pub(crate) fn lookup<T: ProcessMemory>(
        table_addr: usize,
        pos: usize,
        source: &T,
    ) -> Result<usize> {
        if pos < IMMEDIATE_TABLE_SIZE {
            let word: u64 = source.copy_struct(
                table_addr
                    + std::mem::offset_of!(SuccIndexTable, imm_part)
                    + (pos / 9) * std::mem::size_of::<u64>(),
            )?;
            Ok(((word >> ((pos % 9) * 7)) & 0x7f) as usize)
        } else {
            let block_index = (pos - IMMEDIATE_TABLE_SIZE) / 512;
            let block: SuccDictBlock = source.copy_struct(
                table_addr
                    + std::mem::offset_of!(SuccIndexTable, succ_part)
                    + block_index * std::mem::size_of::<SuccDictBlock>(),
            )?;
            let block_bit_index = (pos - IMMEDIATE_TABLE_SIZE) % 512;
            let small_block_index = block_bit_index / 64;
            let small_block_rank = if small_block_index == 0 {
                0
            } else {
                (block.small_block_ranks >> ((small_block_index - 1) * 9)) & 0x1ff
            };
            let popcnt =
                (block.bits[small_block_index] << (63 - block_bit_index % 64)).count_ones();
            Ok(block.rank as usize + small_block_rank as usize + popcnt as usize)
        }
    }
}

macro_rules! ruby_version_v_1_9_1(
    ($ruby_version:ident) => (
        pub mod $ruby_version {
            use std;
            use anyhow::{Context, format_err, Result};
            use bindings::$ruby_version::*;
            use crate::core::process::ProcessMemory;

            get_stack_trace!(rb_thread_struct);
            get_execution_context_from_thread!(rb_thread_struct);
            rstring_as_array_1_9_1!();
            get_ruby_string_1_9_1!();
            get_cfps!();
            get_pos!(rb_iseq_struct);
            get_lineno_1_9_0!();
            get_stack_frame_1_9_1!();
            stack_field_1_9_0!();
            get_thread_status_1_9_0!();
            get_thread_id_1_9_0!();
            get_cfunc_name_unsupported!();
        }
    )
);

macro_rules! ruby_version_v_1_9_2_to_3(
    // support for absolute paths appears for 1.9.2
    ($ruby_version:ident) => (
        pub mod $ruby_version {
            use std;
            use anyhow::{Context, format_err, Result};
            use bindings::$ruby_version::*;
            use crate::core::process::ProcessMemory;

            get_stack_trace!(rb_thread_struct);
            get_execution_context_from_thread!(rb_thread_struct);
            rstring_as_array_1_9_1!();
            get_ruby_string_1_9_1!();
            get_cfps!();
            get_pos!(rb_iseq_struct);
            get_lineno_1_9_0!();
            get_stack_frame_1_9_2!();
            stack_field_1_9_0!();
            get_thread_status_1_9_0!();
            get_thread_id_1_9_0!();
            get_cfunc_name_unsupported!();
        }
    )
);

macro_rules! ruby_version_v_2_0_to_2_2(
    ($ruby_version:ident) => (
       pub mod $ruby_version {
           use std;
           use anyhow::{Context, format_err, Result};
           use bindings::$ruby_version::*;
           use crate::core::process::ProcessMemory;

            // These 4 functions are the
            // core of how the program works. They're essentially a straight port of
            // this gdb script:
            // https://gist.github.com/csfrancis/11376304/raw/7a0450d11e64e3bb7c982b7ad2778f3603188c0f/gdb_ruby_backtrace.py
            // except without using gdb!!
            //
            // `get_cfps` corresponds to
            // (* const rb_thread_struct *(ruby_current_thread_address_location))->cfp
            //
            // `get_ruby_string` is doing ((Struct RString *) address) and then
            // trying one of two ways to get the actual Ruby string out depending
            // on how it's stored
            get_stack_trace!(rb_thread_struct);
            get_execution_context_from_thread!(rb_thread_struct);
            rstring_as_array_1_9_1!();
            get_ruby_string_1_9_1!();
            get_cfps!();
            get_pos!(rb_iseq_struct);
            get_lineno_2_0_0!();
            get_stack_frame_2_0_0!();
            stack_field_1_9_0!();
            get_thread_status_1_9_0!();
            get_thread_id_1_9_0!();
            get_cfunc_name_unsupported!();
        }
    )
);

macro_rules! ruby_version_v_2_3_to_2_4(
    ($ruby_version:ident) => (
       pub mod $ruby_version {
           use std;
           use anyhow::{Context, format_err, Result};
           use bindings::$ruby_version::*;
           use crate::core::process::ProcessMemory;

            get_stack_trace!(rb_thread_struct);
            get_execution_context_from_thread!(rb_thread_struct);
            rstring_as_array_1_9_1!();
            get_ruby_string_1_9_1!();
            get_cfps!();
            get_pos!(rb_iseq_constant_body);
            get_lineno_2_3_0!();
            get_stack_frame_2_3_0!();
            stack_field_1_9_0!();
            get_thread_status_1_9_0!();
            get_thread_id_1_9_0!();
            get_cfunc_name_unsupported!();
        }
    )
);

macro_rules! ruby_version_v2_5_x(
    ($ruby_version:ident) => (
       pub mod $ruby_version {
           use std;
           use anyhow::{Context, format_err, Result};
           use bindings::$ruby_version::*;
           use crate::core::process::ProcessMemory;

            get_stack_trace!(rb_execution_context_struct);
            get_execution_context_from_thread!(rb_execution_context_struct);
            rstring_as_array_1_9_1!();
            get_ruby_string_1_9_1!();
            get_cfps!();
            get_pos!(rb_iseq_constant_body);
            get_lineno_2_5_0!();
            get_stack_frame_2_5_0!();
            stack_field_2_5_0!();
            get_ruby_string_array_2_5_0!();
            get_thread_status_2_5_0!();
            get_thread_id_2_5_0!();
            #[cfg(any(target_os = "freebsd", target_os = "macos", target_os = "windows"))]
            get_cfunc_name_unsupported!();
            #[cfg(target_os = "linux")]
            get_cfunc_name!();
            #[cfg(target_os = "linux")]
            get_classpath_unsupported!();
        }
    )
);

macro_rules! ruby_version_v2_6_x(
    ($ruby_version:ident) => (
       pub mod $ruby_version {
           use std;
           use anyhow::{Context, format_err, Result};
           use bindings::$ruby_version::*;
           use crate::core::process::ProcessMemory;

            get_stack_trace!(rb_execution_context_struct);
            get_execution_context_from_thread!(rb_execution_context_struct);
            rstring_as_array_1_9_1!();
            get_ruby_string_1_9_1!();
            get_ruby_string_array_2_5_0!();
            get_cfps!();
            get_pos!(rb_iseq_constant_body);
            get_lineno_2_6_0!();
            get_stack_frame_2_5_0!();
            stack_field_2_5_0!();
            get_thread_status_2_6_0!();
            get_thread_id_2_5_0!();
            #[cfg(any(target_os = "freebsd", target_os = "macos", target_os = "windows"))]
            get_cfunc_name_unsupported!();
            #[cfg(target_os = "linux")]
            get_cfunc_name!();
            #[cfg(target_os = "linux")]
            get_classpath_unsupported!();
        }
    )
);

macro_rules! ruby_version_v2_7_x(
    ($ruby_version:ident) => (
        pub mod $ruby_version {
            use std;
            use anyhow::{Context, format_err, Result};
            use bindings::$ruby_version::*;
            use crate::core::process::ProcessMemory;

            get_stack_trace!(rb_execution_context_struct);
            get_execution_context_from_thread!(rb_execution_context_struct);
            rstring_as_array_1_9_1!();
            get_ruby_string_1_9_1!();
            get_ruby_string_array_2_5_0!();
            get_cfps!();
            get_pos!(rb_iseq_constant_body);
            get_lineno_2_6_0!();
            get_stack_frame_2_5_0!();
            stack_field_2_5_0!();
            get_thread_status_2_6_0!();
            get_thread_id_2_5_0!();
            get_cfunc_name!();
            get_classpath_unsupported!();
        }
    )
);

macro_rules! ruby_version_v3_0_x(
    ($ruby_version:ident) => (
        pub mod $ruby_version {
            use std;
            use anyhow::{Context, format_err, Result};
            use bindings::$ruby_version::*;
            use crate::core::process::ProcessMemory;

            get_stack_trace!(rb_execution_context_struct);
            get_execution_context_from_vm!();
            rstring_as_array_1_9_1!();
            get_ruby_string_1_9_1!();
            get_ruby_string_array_2_5_0!();
            get_cfps!();
            get_pos!(rb_iseq_constant_body);
            get_lineno_2_6_0!();
            get_stack_frame_2_5_0!();
            stack_field_2_5_0!();
            get_thread_status_2_6_0!();
            get_thread_id_2_5_0!();
            get_cfunc_name!();

            #[allow(non_upper_case_globals)]
            const ruby_fl_type_RUBY_FL_USHIFT: ruby_fl_type = ruby_fl_ushift_RUBY_FL_USHIFT as i32;
            get_classpath_unsupported!();
        }
    )
);

macro_rules! ruby_version_v3_1_x(
    ($ruby_version:ident) => (
        pub mod $ruby_version {
            use std;
            use anyhow::{Context, format_err, Result};
            use bindings::$ruby_version::*;
            use crate::core::process::ProcessMemory;

            get_stack_trace!(rb_execution_context_struct);
            get_execution_context_from_vm!();
            rstring_as_array_3_1_0!();
            get_ruby_string_1_9_1!();
            get_ruby_string_array_2_5_0!();
            get_cfps!();
            get_pos!(rb_iseq_constant_body);
            get_lineno_2_6_0!();
            get_stack_frame_2_5_0!();
            stack_field_2_5_0!();
            get_thread_status_2_6_0!();
            get_thread_id_2_5_0!();
            get_cfunc_name!();

            #[allow(non_upper_case_globals)]
            const ruby_fl_type_RUBY_FL_USHIFT: ruby_fl_type = ruby_fl_ushift_RUBY_FL_USHIFT as i32;
            get_classpath_unsupported!();
        }
    )
);

macro_rules! ruby_version_v3_2_x(
    ($ruby_version:ident) => (
        pub mod $ruby_version {
            use std;
            use anyhow::{Context, format_err, Result};
            use bindings::$ruby_version::*;
            use crate::core::process::ProcessMemory;

            get_stack_trace!(rb_execution_context_struct);
            get_execution_context_from_vm!();
            get_ruby_string_3_2_0!();
            get_ruby_string_array_3_2_0!();
            get_cfps!();
            get_pos!(rb_iseq_constant_body);
            get_lineno_2_6_0!();
            get_stack_frame_2_5_0!();
            stack_field_2_5_0!();
            get_thread_status_2_6_0!();
            get_thread_id_3_2_0!();
            get_cfunc_name!();

            #[allow(non_upper_case_globals)]
            const ruby_fl_type_RUBY_FL_USHIFT: ruby_fl_type = ruby_fl_ushift_RUBY_FL_USHIFT as i32;
            get_classpath_unsupported!();
        }
    )
);

macro_rules! ruby_version_v3_3_x(
    ($ruby_version:ident) => (
        pub mod $ruby_version {
            use std;
            use anyhow::{Context, format_err, Result};
            use bindings::$ruby_version::*;
            use crate::core::process::ProcessMemory;

            get_stack_trace!(rb_execution_context_struct);
            get_execution_context_from_vm!();
            get_ruby_string_3_3_0!();
            get_ruby_string_array_3_2_0!();
            get_cfps!();
            get_pos!(rb_iseq_constant_body);
            get_lineno_2_6_0!();
            iseq_body_3_3_0!();
            get_stack_frame_3_3_0!(iseq);
            stack_field_2_5_0!();
            get_thread_status_2_6_0!();
            get_thread_id_3_2_0!();
            get_cfunc_name!();

            #[allow(non_upper_case_globals)]
            const ruby_fl_type_RUBY_FL_USHIFT: ruby_fl_type = ruby_fl_ushift_RUBY_FL_USHIFT as i32;
            classext_classpath_3_3_0!();
            get_classpath!();
            rb_class_real_3_0_0!();
        }
    )
);

macro_rules! ruby_version_v4_0_x(
    ($ruby_version:ident) => (
        pub mod $ruby_version {
            use std;
            use anyhow::{Context, format_err, Result};
            use bindings::$ruby_version::*;
            use crate::core::process::ProcessMemory;

            get_stack_trace!(rb_execution_context_struct);
            get_execution_context_from_vm!();
            get_ruby_string_3_3_0!();
            get_ruby_string_array_3_2_0!();
            get_cfps!();
            get_pos!(rb_iseq_constant_body);
            get_lineno_2_6_0!();
            iseq_body_3_3_0!();
            get_stack_frame_3_3_0!(iseq);
            stack_field_2_5_0!();
            get_thread_status_2_6_0!();
            get_thread_id_3_2_0!();
            get_cfunc_name!();

            #[allow(non_upper_case_globals)]
            const ruby_fl_type_RUBY_FL_USHIFT: ruby_fl_type = ruby_fl_ushift_RUBY_FL_USHIFT as i32;
            classext_classpath_3_3_0!();
            get_classpath!();
            rb_class_real_4_0_0!();
        }
    )
);

macro_rules! ruby_version_v4_1_x(
    ($ruby_version:ident) => (
        pub mod $ruby_version {
            use std;
            use anyhow::{Context, format_err, Result};
            use bindings::$ruby_version::*;
            use crate::core::process::ProcessMemory;

            get_stack_trace!(rb_execution_context_struct, _iseq);
            get_execution_context_from_vm!();
            get_ruby_string_3_3_0!();
            get_ruby_string_array_3_2_0!();
            get_cfps_4_1_0!();
            get_pos!(rb_iseq_constant_body);
            get_lineno_4_1_0!();
            iseq_body_4_1_0!();
            get_stack_frame_3_3_0!(_iseq);
            stack_field_2_5_0!();
            get_thread_status_2_6_0!();
            get_thread_id_3_2_0!();
            get_cfunc_name!(0x1f);
            get_symbol_string_4_1_0!();

            #[allow(non_upper_case_globals)]
            const ruby_fl_type_RUBY_FL_USHIFT: ruby_fl_type = ruby_fl_ushift_RUBY_FL_USHIFT as i32;
            classext_classpath_4_1_0!();
            get_classpath!();
            rb_class_real_4_0_0!();
        }
    )
);

macro_rules! get_execution_context_from_thread(
    ($thread_type:ident) => (
        pub fn get_execution_context<T: ProcessMemory>(
            current_thread_address_ptr: usize,
            _ruby_vm_address_ptr: usize,
            source: &T,
            _cache: &mut crate::core::types::StackScannerCache,
        ) -> Result<usize> {
            source.copy_struct(current_thread_address_ptr)
                .context("couldn't read current thread pointer")
        }
    )
);

macro_rules! get_execution_context_from_vm(
    () => (
        // To get a stack trace on Ruby 3 and later, we need to walk memory to find the main
        // thread's execution context:
        //
        //                       ruby_vm_address_ptr
        //                              |  read one word
        //                              v
        //                           vm_addr
        //  +--------------------------------------------------+
        //  |  rb_vm_struct                                     |   stage 1
        //  |    word 0   ...                                   |   scan_words() finds the first word w where
        //  |    word k   <main thread> --------------------+   |   is_running_thread(w, vm_addr)
        //  |    ...                                        |   |
        //  +-----------------------------------------------|---+
        //                                                  |
        //              +-----------------------------------+
        //              v
        //        main_thread_addr
        //  +--------------------------------------------------+
        //  |  rb_thread_struct                                 |
        //  |   +24  ractor  --------------------------------+  |
        //  |   +32  vm       == vm_addr                     |  |
        //  |   +48  ec       fallback if stage 2 fails      |  |
        //  +------------------------------------------------|--+
        //                                                   |
        //              +------------------------------------+
        //              v
        //           ractor_addr
        //  +--------------------------------------------------+
        //  |  rb_ractor_struct                                 |   stage 2
        //  |    ...                                            |   scan_words() finds the first word that validates AND
        //  |    word     threads.running_ec ---------------+   |   whose thread's ractor == ractor_addr
        //  |    ...                                        |   |
        //  +-----------------------------------------------|---+
        //                                                  |
        //                                                  v
        //                                               ec_addr    <- returned by get_execution_context

        // Upper bound on a plausible VM stack, in words
        const MAX_VM_STACK_WORDS: usize = 3_000_000;

        // Words read at a time when looking for a field whose exact offset we don't know
        const SCAN_CHUNK_WORDS: usize = 32;
        // The main thread pointer sits a few words into rb_vm_struct
        const VM_SCAN_CHUNKS: usize = 2;
        // running_ec is most of the way into rb_ractor_struct, behind sub-structs whose size
        // depends on the platform's lock and scheduler types
        const RACTOR_SCAN_CHUNKS: usize = 4;

        /// The offsets at which rb_execution_context_struct's thread_ptr may sit, in the order
        /// to try them. This is a workaround for different struct layouts between Linux (used
        /// to generate our bindings) and Windows.
        fn thread_ptr_offsets() -> [usize; 2] {
            let without_vm_clock = std::mem::offset_of!(rb_execution_context_struct, thread_ptr);
            [without_vm_clock, without_vm_clock + std::mem::size_of::<usize>()]
        }

        /// Checks that `ec_addr` points at an execution context that is currently running on a
        /// thread belonging to the VM at `vm_addr`, and returns that thread's address.
        ///
        ///  ec_addr
        ///  +---------------------------------------+
        ///  |  rb_execution_context_struct          |
        ///  |   +0   vm_stack       ----> stack_start
        ///  |   +8   vm_stack_size  ----> n words          cfp must land in
        ///  |   +16  cfp            ----------------> [stack_start, stack_start + n*8)
        ///  |                                              and 0 < n <= MAX_VM_STACK_WORDS
        ///  |   +48  thread_ptr  --+                |
        ///  |   (+56 on windows due to USE_VM_CLOCK |
        ///  +----------------------|----------------+
        ///                         |
        ///                         v
        ///                   thread_addr
        ///  +---------------------------------------+
        ///  |  rb_thread_struct                     |
        ///  |   +32  vm  ---> must == vm_addr       |
        ///  |   +48  ec  --+                        |
        ///  +--------------|------------------------+
        ///                 |
        ///                 +---> must == ec_addr
        fn validate_execution_context<T: ProcessMemory>(
            ec_addr: usize,
            vm_addr: usize,
            source: &T,
        ) -> Option<usize> {
            if ec_addr == 0 {
                return None;
            }
            let ec: rb_execution_context_struct = source.copy_struct(ec_addr).ok()?;

            let stack_start = ec.vm_stack as usize;
            let stack_words = ec.vm_stack_size as usize;
            if stack_start == 0 || stack_words == 0 || stack_words > MAX_VM_STACK_WORDS {
                return None;
            }
            let cfp = ec.cfp as usize;
            if cfp < stack_start || cfp >= stack_start + stack_words * std::mem::size_of::<VALUE>() {
                return None;
            }

            for thread_ptr_offset in thread_ptr_offsets().iter() {
                let thread_addr: usize = match source.copy_struct(ec_addr + thread_ptr_offset) {
                    Ok(addr) => addr,
                    Err(_) => continue,
                };
                if thread_addr == 0 {
                    continue;
                }
                let thread_ec = source
                    .copy_struct::<usize>(thread_addr + std::mem::offset_of!(rb_thread_struct, ec)).ok();
                if thread_ec != Some(ec_addr) {
                    continue;
                }
                let thread_vm = source
                    .copy_struct::<usize>(thread_addr + std::mem::offset_of!(rb_thread_struct, vm)).ok();
                if thread_vm != Some(vm_addr) {
                    continue;
                }
                return Some(thread_addr);
            }
            None
        }

        /// Scans the words of the struct at `addr` for the first one `accept` matches, returning
        /// it along with the address of the word itself
        fn scan_words<T, F>(
            addr: usize,
            chunks: usize,
            source: &T,
            mut accept: F,
        ) -> Option<(usize, usize)>
        where
            T: ProcessMemory,
            F: FnMut(usize) -> bool,
        {
            for chunk in 0..chunks {
                let chunk_addr = addr + chunk * SCAN_CHUNK_WORDS * std::mem::size_of::<usize>();
                let words: [usize; SCAN_CHUNK_WORDS] = match source.copy_struct(chunk_addr) {
                    Ok(words) => words,
                    Err(_) => break,
                };
                for (idx, &word) in words.iter().enumerate() {
                    if accept(word) {
                        return Some((word, chunk_addr + idx * std::mem::size_of::<usize>()));
                    }
                }
            }
            None
        }

        /// True if `addr` points at a thread of the VM that is running an execution context
        fn is_running_thread<T: ProcessMemory>(addr: usize, vm_addr: usize, source: &T) -> bool {
            if addr == 0 {
                return false;
            }
            match source.copy_struct::<usize>(addr + std::mem::offset_of!(rb_thread_struct, vm)) {
                Ok(thread_vm) if thread_vm == vm_addr => {}
                _ => return false,
            }
            match source.copy_struct::<usize>(addr + std::mem::offset_of!(rb_thread_struct, ec)) {
                Ok(thread_ec) => {
                    validate_execution_context(thread_ec, vm_addr, source) == Some(addr)
                }
                Err(_) => false,
            }
        }

        fn thread_ractor<T: ProcessMemory>(thread_addr: usize, source: &T) -> Option<usize> {
            source.copy_struct(thread_addr + std::mem::offset_of!(rb_thread_struct, ractor)).ok()
        }

        pub fn get_execution_context<T: ProcessMemory>(
            _current_thread_address_ptr: usize,
            ruby_vm_address_ptr: usize,
            source: &T,
            cache: &mut crate::core::types::StackScannerCache,
        ) -> Result<usize> {
            let vm_addr: usize = source.copy_struct(ruby_vm_address_ptr)
                .context("couldn't read Ruby VM pointer")?;

            if let Some(slot) = cache.ec_pointer_slot() {
                match source.copy_struct::<usize>(slot) {
                    Ok(ec_addr) if validate_execution_context(ec_addr, vm_addr, source).is_some() => {
                        return Ok(ec_addr);
                    }
                    _ => cache.clear_ec_pointer_slot(),
                }
            }

            let main_thread_addr = scan_words(vm_addr, VM_SCAN_CHUNKS, source, |word| {
                is_running_thread(word, vm_addr, source)
            })
            .map(|(addr, _)| addr)
            .ok_or_else(|| format_err!("couldn't find the main thread in the Ruby VM struct"))?;

            let ractor_addr = thread_ractor(main_thread_addr, source)
                .ok_or_else(|| format_err!("couldn't read the main thread's ractor"))?;

            let running = scan_words(ractor_addr, RACTOR_SCAN_CHUNKS, source, |word| {
                match validate_execution_context(word, vm_addr, source) {
                    Some(thread_addr) => thread_ractor(thread_addr, source) == Some(ractor_addr),
                    None => false,
                }
            });
            if let Some((ec_addr, slot)) = running {
                cache.set_ec_pointer_slot(slot);
                return Ok(ec_addr);
            }

            debug!("No running execution context in the main ractor; using the main thread's");
            let main_thread_ec: usize = source
                .copy_struct(main_thread_addr + std::mem::offset_of!(rb_thread_struct, ec))
                .context("couldn't read the main thread's execution context")?;
            if validate_execution_context(main_thread_ec, vm_addr, source).is_some() {
                return Ok(main_thread_ec);
            }

            Err(format_err!("couldn't find execution context"))
        }
    )
);

macro_rules! get_stack_trace(
    ($thread_type:ident) => (
        get_stack_trace!($thread_type, iseq);
    );
    ($thread_type:ident, $cfp_iseq:ident) => (
        use crate::core::process::Pid;
        use crate::core::types::{StackFrame, StackTrace};

        pub fn get_stack_trace<T: ProcessMemory>(
            ruby_current_thread_address_location: usize,
            ruby_vm_address_location: usize,
            ruby_global_symbols_address_location: Option<usize>,
            source: &T,
            pid: Pid,
            on_cpu: bool,
            cache: &mut crate::core::types::StackScannerCache,
        ) -> Result<Option<StackTrace>, anyhow::Error> {
            let current_thread_addr: usize = get_execution_context(ruby_current_thread_address_location, ruby_vm_address_location, source, cache)
                .context("couldn't get execution context")?;
            let thread: $thread_type = source.copy_struct(current_thread_addr)
                .context("couldn't get current thread")?;

            if on_cpu && get_thread_status(&thread, source)? != 0 /* THREAD_RUNNABLE */ {
                // This is in addition to any OS-specific checks for thread activity, and provides
                // an extra measure of reliability for targets that don't have them. It also works
                // for coredump targets.
                return Ok(None);
            }
            let on_cpu_state = if on_cpu { Some(true) } else { None };

            let thread_id = match get_thread_id(&thread, source) {
                Ok(tid) => Some(tid),
                Err(e) => {
                    debug!("Couldn't get thread ID: {}", e);
                    None
                },
            };
            if stack_field(&thread) as usize == 0 || thread.cfp as usize == stack_base(&thread) as usize {
                // No VM stack yet, or cfp still points at the dummy frame that
                // rb_ec_initialize_vm_stack pushes. Because no Ruby frames exist yet, we report
                // a C function instead of an error.
                return Ok(Some(StackTrace {
                    pid: Some(pid),
                    trace: vec![StackFrame::unknown_c_function()],
                    thread_id,
                    time: Some(SystemTime::now()),
                    on_cpu: on_cpu_state,
                }));
            }
            let mut trace = Vec::new();
            let cfps = get_cfps(thread.cfp as usize, stack_base(&thread) as usize, source)?;
            for cfp in cfps.iter() {
                let cfunc = ruby_frame_cfunc(&cfp, source)?;

                if !cfunc && cfp.pc as usize != 0 {
                    let iseq_struct: rb_iseq_struct = source.copy_struct(cfp.$cfp_iseq as usize)
                        .context("couldn't copy iseq struct")?;

                    let label_path  = get_stack_frame(&iseq_struct, &cfp, source, cache);
                    match label_path {
                        Ok(call)  => trace.push(call),
                        Err(x) => {
                            debug!("Error: {:#?}", x);
                            debug!("cfp: {:?}", cfp);
                            debug!("thread: {:?}", thread);
                            debug!("iseq struct: {:?}", iseq_struct);
                            // this is a heuristic: the intent of this is that it skips function calls into C extensions
                            if trace.len() > 0 {
                                debug!("Skipping function call, possibly into C extension");
                            } else {
                                return Err(x);
                            }
                        }
                    }
                } else {
                    let mut frame = StackFrame::unknown_c_function();
                    if let Some(global_symbols_addr) = ruby_global_symbols_address_location {
                        match get_cfunc_name(cfp, global_symbols_addr, source, pid, cache) {
                            Ok(name) => {
                                frame = StackFrame{
                                    name: format!("{} [c function]", name),
                                    relative_path: "(unknown)".to_string(),
                                    absolute_path: None,
                                    lineno: None,
                                };
                            },
                            Err(e) => {
                                debug!("Unknown C function: {:?}", e);
                            }
                        }
                    }
                    trace.push(frame);
                    continue;
                }
            }
            Ok(Some(StackTrace{trace, pid: Some(pid), thread_id, time: Some(SystemTime::now()), on_cpu: on_cpu_state}))
        }

        use proc_maps::{maps_contain_addr, MapRange};
        use std::time::SystemTime;

        // Checks whether the address looks even vaguely like a thread struct, mostly by making sure its
        // addresses are reasonable
        fn could_be_thread(thread: &$thread_type, all_maps: &[MapRange]) -> bool {
            maps_contain_addr(thread.tag as usize, all_maps) &&
                maps_contain_addr(thread.cfp as usize, all_maps) &&
                maps_contain_addr(stack_field(thread) as usize, all_maps) &&
                stack_size_field(thread) < 3_000_000
        }

        fn stack_base(thread: &$thread_type) -> i64 {
            // Ruby stack grows down, starting at
            //   ruby_current_thread->stack + ruby_current_thread->stack_size - 1 * sizeof(rb_control_frame_t)
            // We must skip two dummy frames:
            // https://github.com/ruby/ruby/blob/5445e0435260b449decf2ac16f9d09bae3cafe72/vm_backtrace.c#L477-L485%C2%A
            //
            // The base of the call stack is therefore at
            //   stack + stack_size * sizeof(VALUE) - sizeof(rb_control_frame_t)
            // (with everything in bytes).
            stack_field(thread) + (stack_size_field(thread) * std::mem::size_of::<VALUE>() as i64) - (1 * std::mem::size_of::<rb_control_frame_t>() as i64)
        }

        pub fn is_maybe_thread<T>(candidate_thread_addr: usize, candidate_thread_addr_ptr: usize, source: &T, all_maps: &[MapRange]) -> bool where T: ProcessMemory {
            if !maps_contain_addr(candidate_thread_addr, all_maps) {
                return false;
            }

            let thread: $thread_type = match source.copy_struct(candidate_thread_addr) {
                Ok(x) => x,
                _ => { return false; },
            };

            if !could_be_thread(&thread, &all_maps) {
                return false;
            }

            // finally, try to get an actual stack trace from the source and see if it works
            get_stack_trace(candidate_thread_addr_ptr, 0, None, source, 0, false, &mut Default::default()).is_ok()
        }
    )
);

macro_rules! stack_field_1_9_0(
    () => (
        fn stack_field(thread: &rb_thread_struct) -> i64 {
            thread.stack as i64
        }

        fn stack_size_field(thread: &rb_thread_struct) -> i64 {
            thread.stack_size as i64
        }
    )
);

macro_rules! stack_field_2_5_0(
    () => (
        fn stack_field(thread: &rb_execution_context_struct) -> i64 {
            thread.vm_stack as i64
        }

        fn stack_size_field(thread: &rb_execution_context_struct) -> i64 {
            thread.vm_stack_size as i64
        }
    )
);

macro_rules! get_thread_status_1_9_0(
    () => (
        fn get_thread_status<T>(thread_struct: &rb_thread_struct, _source: &T) -> Result<u32> {
            Ok(thread_struct.status as u32)
        }
    )
);

macro_rules! get_thread_status_2_5_0(
    () => (
        fn get_thread_status<T>(thread_struct: &rb_execution_context_struct, source: &T)
                            -> Result<u32> where T: ProcessMemory {
            let thread: rb_thread_struct = source.copy_struct(thread_struct.thread_ptr as usize)
                .with_context(|| format!("couldn't copy rb_thread_struct at {:#x}", thread_struct.thread_ptr as usize))?;
            Ok(thread.status as u32)
        }
    )
);

// ->status changed into a bitfield
macro_rules! get_thread_status_2_6_0(
    () => (
        fn get_thread_status<T>(thread_struct: &rb_execution_context_struct, source: &T)
                            -> Result<u32> where T: ProcessMemory {
            let thread: rb_thread_struct = source.copy_struct(thread_struct.thread_ptr as usize)
                .with_context(|| format!("couldn't copy rb_thread_struct at {:#x}", thread_struct.thread_ptr as usize))?;
            Ok(thread.status() as u32)
        }
    )
);

macro_rules! get_thread_id_1_9_0(
    () => (
        fn get_thread_id<T>(thread_struct: &rb_thread_struct, _source: &T) -> Result<usize> {
            Ok(thread_struct.thread_id as usize)
        }
    )
);

macro_rules! get_thread_id_2_5_0(
    () => (
        fn get_thread_id<T>(thread_struct: &rb_execution_context_struct, source: &T)
                            -> Result<usize> where T: ProcessMemory {
            let thread: rb_thread_struct = source.copy_struct(thread_struct.thread_ptr as usize)
                .context("couldn't copy thread struct")?;
            Ok(thread.thread_id as usize)
        }
    )
);

macro_rules! get_thread_id_3_2_0(
    () => (
        fn get_thread_id<T>(thread_struct: &rb_execution_context_struct, source: &T)
                            -> Result<usize> where T: ProcessMemory {
            let thread: rb_thread_struct = source.copy_struct(thread_struct.thread_ptr as usize)
                .context("couldn't copy thread struct")?;
            if thread.nt.is_null() {
                return Err(format_err!("native thread pointer is NULL"));
            }
            let native_thread: rb_native_thread = source.copy_struct(thread.nt as usize)
                .context("couldn't copy native thread struct")?;
            Ok(native_thread.thread_id as usize)
        }
    )
);

struct FramePaths {
    relative: String,
    absolute: Option<String>,
    complete: bool,
}

impl FramePaths {
    fn read(
        relative: usize,
        absolute: usize,
        read_string: impl Fn(usize) -> anyhow::Result<String>,
    ) -> anyhow::Result<Self> {
        const QNIL_WITH_FLONUM: usize = 0x04;
        const QNIL_WITHOUT_FLONUM: usize = 0x02;

        let relative = read_string(relative)?;
        let absolute = match absolute {
            QNIL_WITH_FLONUM | QNIL_WITHOUT_FLONUM => Ok(None),
            addr => read_string(addr).map(Some),
        };
        Ok(Self {
            relative,
            complete: absolute.is_ok(),
            absolute: absolute.unwrap_or(None),
        })
    }
}

macro_rules! get_ruby_string_array_2_5_0(
    () => (
        fn get_ruby_string_array<T>(addr: usize, string_class: usize, source: &T) -> Result<super::FramePaths> where T: ProcessMemory {
            // todo: we're doing an extra copy here for no reason
            let rstring: RString = source.copy_struct(addr).context("couldn't copy RString")?;
            if rstring.basic.klass as usize == string_class {
                let s = get_ruby_string(addr, source)?;
                return Ok(super::FramePaths { relative: s.clone(), absolute: Some(s), complete: true });
            }
            // otherwise it's an RArray
            let rarray: RArray = source.copy_struct(addr).context("couldn't copy RArray")?;
            // TODO: this assumes that the array contents are stored inline and not on the heap
            // I think this will always be true but we should check instead
            // the reason I am not checking is that I don't know how to check yet
            let path_addr: usize = unsafe { rarray.as_.ary[0] as usize }; // 0 => relative path
            let abs_path_addr: usize = unsafe { rarray.as_.ary[1] as usize }; // 1 => absolute path
            super::FramePaths::read(path_addr, abs_path_addr, |addr| get_ruby_string(addr, source))
        }
    )
);

macro_rules! get_ruby_string_array_3_2_0(
    () => (
        fn get_ruby_string_array<T>(addr: usize, string_class: usize, source: &T) -> Result<super::FramePaths> where T: ProcessMemory {
            let rstring: RString = source.copy_struct(addr).context("couldn't copy RString")?;
            if rstring.basic.klass as usize == string_class {
                let s = get_ruby_string(addr, source)?;
                return Ok(super::FramePaths { relative: s.clone(), absolute: Some(s), complete: true });
            }

            // Due to VWA in ruby 3.2, we can't get the exact length of the RArray. So,
            // we use these inline structs and assume that there are at least two array
            // elements when we're reading a pathobj.
            #[repr(C)]
            #[derive(Copy, Clone)]
            struct PaddedRArray {
                pub basic: RBasic,
                pub as_: PaddedRArray__bindgen_ty_1,
            }
            #[repr(C)]
            #[derive(Copy, Clone)]
            union PaddedRArray__bindgen_ty_1 {
                pub heap: RArray__bindgen_ty_1__bindgen_ty_1,
                pub ary: [VALUE; 2usize],
            }

            // otherwise it's an RArray
            let rarray: PaddedRArray = source.copy_struct(addr).context("couldn't copy RArray")?;
            // TODO: this assumes that the array contents are stored inline and not on the heap
            // I think this will always be true but we should check instead
            // the reason I am not checking is that I don't know how to check yet
            let path_addr: usize = unsafe { rarray.as_.ary[0] as usize }; // 0 => relative path
            let abs_path_addr: usize = unsafe { rarray.as_.ary[1] as usize }; // 1 => absolute path

            super::FramePaths::read(path_addr, abs_path_addr, |addr| get_ruby_string(addr, source))
        }
    )
);

macro_rules! rstring_as_array_1_9_1(
    () => (
        unsafe fn rstring_as_array(rstring: RString) -> [::std::os::raw::c_char; 24usize] {
            rstring.as_.ary
        }
    )
);

macro_rules! rstring_as_array_3_1_0(
    () => (
        unsafe fn rstring_as_array(rstring: RString) -> [::std::os::raw::c_char; 24usize] {
            rstring.as_.embed.ary
        }
    )
);

macro_rules! get_ruby_string_1_9_1(
    () => (
        fn get_ruby_string<T>(
            addr: usize,
            source: &T
        ) -> Result<String> where T: ProcessMemory {
            let vec = {
                let rstring: RString = source.copy_struct(addr).context("couldn't copy rstring")?;
                // See RSTRING_NOEMBED and RUBY_FL_USER1
                let is_embedded_string = rstring.basic.flags & 1 << 13 == 0;
                if is_embedded_string {
                    unsafe { std::ffi::CStr::from_ptr(rstring_as_array(rstring).as_ref().as_ptr()) }
                    .to_bytes()
                    .to_vec()
                } else {
                    unsafe {
                        let addr = rstring.as_.heap.ptr as usize;
                        let len = rstring.as_.heap.len as usize;
                        source.copy(addr as usize, len).context("couldn't copy ruby string from heap")?
                    }
                }
            };

            String::from_utf8(vec).context("couldn't convert ruby string bytes to string")
        }
    )
);

macro_rules! get_ruby_string_3_2_0(
    () => (
        fn get_ruby_string<T>(
            addr: usize,
            source: &T
        ) -> Result<String> where T: ProcessMemory {
            let rstring: RString = source.copy_struct(addr).context("couldn't copy rstring")?;
            // See RSTRING_NOEMBED and RUBY_FL_USER1
            let is_embedded_string = rstring.basic.flags & 1 << 13 == 0;
            if is_embedded_string {
                // Workaround for Windows strings until we have OS-specific bindings
                #[cfg(target_os = "windows")]
                let addr = addr + 4;

                // The introduction of Variable Width Allocation (VWA) for strings means that
                // the length of embedded strings varies at runtime. Instead of assuming a
                // constant length, we need to read the length from the struct.
                //
                // See https://bugs.ruby-lang.org/issues/18239
                let embedded_str_bytes = source.copy(
                    addr + std::mem::size_of::<RBasic>() + std::mem::size_of::<std::os::raw::c_long>(),
                    unsafe { rstring.as_.embed.len } as usize
                ).context("couldn't copy rstring")?;
                return String::from_utf8(embedded_str_bytes).context("couldn't convert ruby string bytes to string")
            } else {
                unsafe {
                    let addr = rstring.as_.heap.ptr as usize;
                    let len = rstring.as_.heap.len as usize;
                    let heap_str_bytes = source.copy(addr as usize, len).context("couldn't copy ruby string from heap")?;
                    return String::from_utf8(heap_str_bytes).context("couldn't convert ruby string bytes to string");
                }
            }
        }
    )
);

macro_rules! get_ruby_string_3_3_0(
    () => (
        fn get_ruby_string<T>(
            addr: usize,
            source: &T
        ) -> Result<String> where T: ProcessMemory {
            let rstring: RString = source.copy_struct(addr).context("couldn't copy rstring")?;
            if rstring.len > 1_000_000 {
                return Err(anyhow::anyhow!("string length {} for string at {:X} appears invalid", rstring.len, addr));
            }
            // See RSTRING_NOEMBED and RUBY_FL_USER1
            let is_embedded_string = rstring.basic.flags & 1 << 13 == 0;
            if is_embedded_string {
                // Workaround for Windows strings until we have OS-specific bindings
                #[cfg(target_os = "windows")]
                let addr = addr + 4;

                // The introduction of Variable Width Allocation (VWA) for strings means that
                // the length of embedded strings varies at runtime. Instead of assuming a
                // constant length, we need to read the length from the struct.
                //
                // See https://bugs.ruby-lang.org/issues/18239
                let embedded_str_bytes = source.copy(
                    addr + std::mem::size_of::<RBasic>() + std::mem::size_of::<std::os::raw::c_long>(),
                    rstring.len as usize
                ).context("couldn't copy rstring")?;
                return String::from_utf8(embedded_str_bytes).context("couldn't convert ruby string bytes to string")
            } else {
                unsafe {
                    let addr = rstring.as_.heap.ptr as usize;
                    let len = rstring.len as usize;
                    let heap_str_bytes = source.copy(addr as usize, len).context("couldn't copy ruby string from heap")?;
                    return String::from_utf8(heap_str_bytes).context("couldn't convert ruby string bytes to string");
                }
            }
        }
    )
);

macro_rules! get_stack_frame_1_9_1(
    () => (
        fn get_stack_frame<T>(
            iseq_struct: &rb_iseq_struct,
            cfp: &rb_control_frame_t,
            source: &T,
            _cache: &mut crate::core::types::StackScannerCache,
            ) -> Result<StackFrame> where T: ProcessMemory {
            Ok(StackFrame{
                name: get_ruby_string(iseq_struct.name as usize, source)?,
                relative_path: get_ruby_string(iseq_struct.filename as usize, source)?,
                absolute_path: None,
                lineno: match get_lineno(iseq_struct, cfp, source) {
                    Ok(lineno) => Some(lineno),
                    Err(e) => {
                        warn!("couldn't get lineno: {}", e);
                        None
                    },
                }
            })
        }
    )
);

macro_rules! get_stack_frame_1_9_2(
    () => (
        fn get_stack_frame<T>(
            iseq_struct: &rb_iseq_struct,
            cfp: &rb_control_frame_t,
            source: &T,
            _cache: &mut crate::core::types::StackScannerCache,
            ) -> Result<StackFrame> where T: ProcessMemory {
            Ok(StackFrame{
                name: get_ruby_string(iseq_struct.name as usize, source)?,
                relative_path: get_ruby_string(iseq_struct.filename as usize, source)?,
                absolute_path: Some(get_ruby_string(iseq_struct.filepath as usize, source)?),
                lineno: match get_lineno(iseq_struct, cfp, source) {
                    Ok(lineno) => Some(lineno),
                    Err(e) => {
                        warn!("couldn't get lineno: {}", e);
                        None
                    },
                }
            })
        }
    )
);

macro_rules! get_stack_frame_2_0_0(
    () => (
        fn get_stack_frame<T>(
            iseq_struct: &rb_iseq_struct,
            cfp: &rb_control_frame_t,
            source: &T,
            _cache: &mut crate::core::types::StackScannerCache,
        ) -> Result<StackFrame> where T: ProcessMemory {
            Ok(StackFrame{
                name: get_ruby_string(iseq_struct.location.label as usize, source)?,
                relative_path: get_ruby_string(iseq_struct.location.path as usize, source)?,
                absolute_path: Some(get_ruby_string(iseq_struct.location.absolute_path as usize, source)?),
                lineno: match get_lineno(iseq_struct, cfp, source) {
                    Ok(lineno) => Some(lineno),
                    Err(e) => {
                        warn!("couldn't get lineno: {}", e);
                        None
                    },
                }
            })
        }
    )
);

macro_rules! get_stack_frame_2_3_0(
    () => (
        fn get_stack_frame<T>(
            iseq_struct: &rb_iseq_struct,
            cfp: &rb_control_frame_t,
            source: &T,
            _cache: &mut crate::core::types::StackScannerCache,
        ) -> Result<StackFrame> where T: ProcessMemory {
            let body: rb_iseq_constant_body = source.copy_struct(iseq_struct.body as usize)
                .with_context(|| format!("couldn't copy rb_iseq_constant_body at {:#x}", iseq_struct.body as usize))?;
            Ok(StackFrame{
                name: get_ruby_string(body.location.label as usize, source)?,
                relative_path: get_ruby_string(body.location.path as usize, source)?,
                absolute_path: Some(get_ruby_string(body.location.absolute_path as usize, source)?),
                lineno: match get_lineno(&body, cfp, source) {
                    Ok(lineno) => Some(lineno),
                    Err(e) => {
                        warn!("couldn't get lineno: {}", e);
                        None
                    },
                }
            })
        }
    )
);

macro_rules! get_stack_frame_2_5_0(
    () => (
        fn get_stack_frame<T>(
            iseq_struct: &rb_iseq_struct,
            cfp: &rb_control_frame_t,
            source: &T,
            _cache: &mut crate::core::types::StackScannerCache,
        ) -> Result<StackFrame> where T: ProcessMemory {
            if iseq_struct.body.is_null() {
                return Err(format_err!("iseq body is null"));
            }
            let body: rb_iseq_constant_body = source.copy_struct(iseq_struct.body as usize)
                .context("couldn't copy rb_iseq_constant_body")?;
            let rstring: RString = source.copy_struct(body.location.label as usize)
                .context("couldn't copy RString")?;
            let paths = get_ruby_string_array(
                body.location.pathobj as usize,
                rstring.basic.klass as usize,
                source
            ).context("couldn't get ruby string from iseq body")?;
            Ok(StackFrame{
                name: get_ruby_string(body.location.label as usize, source)?,
                relative_path: paths.relative,
                absolute_path: paths.absolute,
                lineno: match get_lineno(&body, cfp, source) {
                    Ok(lineno) => Some(lineno),
                    Err(e) => {
                        warn!("couldn't get lineno: {}", e);
                        None
                    },
                }
            })
        }
    )
);

macro_rules! get_classpath_unsupported(
    () => (
        use crate::core::types::{ClassPath, MethodKey};

        fn get_classpath<T>(
            _cme: usize,
            _source: &T,
        ) -> Result<ClassPath> where T: ProcessMemory {
            Ok(ClassPath::unqualified())
        }
    )
);

macro_rules! rb_class_real_3_0_0(
    () => (
        pub(crate) fn rb_class_real<T>(
            klass: usize,
            source: &T,
        ) -> Result<usize> where T: ProcessMemory {
            const RUBY_T_ICLASS: usize = 0x1c;
            const RUBY_FL_SINGLETON: usize = ruby_fl_type_RUBY_FL_SINGLETON as usize;
            // Stops the walk from looping forever on a cycle read while the VM is changing memory.
            const MAX_CLASS_CHAIN: usize = 4096;

            // https://github.com/ruby/ruby/blob/v3_4_5/object.c#L290
            let mut klass = klass;
            let mut rbasic: RBasic = source.copy_struct(klass).with_context(|| format!("couldn't copy RBasic at {:#x}", klass))?;
            let mut hops = 0;
            while (rbasic.flags & (RUBY_T_ICLASS | RUBY_FL_SINGLETON) != 0) {
                hops += 1;
                if hops > MAX_CLASS_CHAIN {
                    return Err(format_err!("class chain longer than {} entries", MAX_CLASS_CHAIN));
                }
                let rclass: RClass = source.copy_struct(klass).with_context(|| format!("couldn't copy RClass at {:#x}", klass))?;
                klass = rclass.super_;
                rbasic = source.copy_struct(klass).with_context(|| format!("couldn't copy RBasic at {:#x}", klass))?;
            }
            Ok(klass)
        }
    )
);

// As part of ruby 4.0.0 [0], the super field was moved from RClass [1] to rb_classext_struct [2].
//
// [0]: https://github.com/ruby/ruby/commit/382645d440d5da66a0c04557f3ff2ca226de3a27
// [1]: https://github.com/ruby/ruby/blob/7a5688e2a27668e48f8d6ff4af5b2208b98a2f5e/internal/class.h#L82
// [2]: https://github.com/ruby/ruby/blob/b49ff7cc700ffdba26fabaaf8167eee189797edf/internal/class.h#L81
macro_rules! rb_class_real_4_0_0(
    () => (
        pub(crate) fn rb_class_real<T>(
            klass: usize,
            source: &T,
        ) -> Result<usize> where T: ProcessMemory {
            const RUBY_T_ICLASS: usize = 0x1c;
            const RUBY_FL_SINGLETON: usize = ruby_fl_type_RUBY_FL_SINGLETON as usize;
            // Stops the walk from looping forever on a cycle read while the VM is changing memory.
            const MAX_CLASS_CHAIN: usize = 4096;

            // https://github.com/ruby/ruby/blob/v3_4_5/object.c#L290
            let mut klass = klass;
            let mut rbasic: RBasic = source.copy_struct(klass).with_context(|| format!("couldn't copy RBasic at {:#x}", klass))?;
            let mut hops = 0;
            while (rbasic.flags & (RUBY_T_ICLASS | RUBY_FL_SINGLETON) != 0) {
                hops += 1;
                if hops > MAX_CLASS_CHAIN {
                    return Err(format_err!("class chain longer than {} entries", MAX_CLASS_CHAIN));
                }
                let rclass_ext: RClass_and_rb_classext_t = source.copy_struct(klass).with_context(|| format!("couldn't copy RClass_and_rb_classext_t at {:#x}", klass))?;
                klass = rclass_ext.classext.super_;
                rbasic = source.copy_struct(klass).with_context(|| format!("couldn't copy RBasic at {:#x}", klass))?;
            }
            Ok(klass)
        }
    )
);

macro_rules! classext_classpath_3_3_0(
    () => (
        fn classext_classpath(ext: &RClass_and_rb_classext_t) -> usize {
            ext.classext.classpath as usize
        }
    )
);

// Ruby 4.1 moved the class path into a union that's shared with singleton classes and iclasses.
// The slot is unused in singleton classes, and callers resolve iclasses to their module first.
// https://github.com/ruby/ruby/blob/v4_1_0/internal/class.h#L65
macro_rules! classext_classpath_4_1_0(
    () => (
        fn classext_classpath(ext: &RClass_and_rb_classext_t) -> usize {
            unsafe { ext.classext.as_.class.classpath as usize }
        }
    )
);

macro_rules! get_classpath(
    () => (
        use crate::core::types::{ClassPath, MethodKey};

        // https://github.com/ruby/ruby/blob/v3_3_0/variable.c#L260
        fn rb_tmp_class_path<T>(
            klass: usize,
            source: &T,
        ) -> Result<usize> where T: ProcessMemory {
            const RUBY_T_MODULE: usize = 0x3;
            // https://github.com/ruby/ruby/blob/c149708018135595b2c19c5f74baf9475674f394/include/ruby/internal/value_type.h#L142
            const RUBY_T_MASK: usize = 0x1f;

            let ext: RClass_and_rb_classext_t = source.copy_struct(klass).with_context(|| format!("couldn't copy RClass_and_rb_classext_t at {:#x}", klass))?;
            let mut path_addr = if classext_classpath(&ext) == 0 {
                0x0f // Qnil
            } else {
                classext_classpath(&ext)
            };

            let rbasic: RBasic = source.copy_struct(klass).with_context(|| format!("couldn't copy RBasic at {:#x}", klass))?;
            if rbasic.flags & RUBY_T_MASK == RUBY_T_MODULE {
                // Ruby uses rbasic.klass here, but that may be a singleton class, which doesn't have a
                // name. The real class is more useful, e.g. "Refinement".
                // https://github.com/ruby/ruby/blob/v3_4_5/variable.c#L359
                let real_klass = rb_class_real(rbasic.klass, source)?;
                let ext: RClass_and_rb_classext_t = source.copy_struct(real_klass).with_context(|| format!("couldn't copy RClass_and_rb_classext_t at {:#x}", real_klass))?;
                path_addr = match classext_classpath(&ext) {
                    0 => 0x0f, // Qnil
                    // Looking up the global symbol is not needed
                    // we can just compare the string value, albeit less efficient
                    classpath if get_ruby_string(classpath, source)? == "Module" => 0x00, // QFalse
                    classpath => classpath,
                };
            }
            return Ok(path_addr);
        }

        // https://github.com/ruby/ruby/blob/v3_3_0/variable.c#L283
        // note the logic of https://github.com/ruby/ruby/blob/v3_3_0/variable.c#L239
        // is folded in here, and the base case of the returning classpath
        // early if it is a valid string is also moved here
        fn rb_class_path<T>(
            klass: usize,
            singleton: bool,
            source: &T,
        ) -> Result<ClassPath> where T: ProcessMemory {

            let ext: RClass_and_rb_classext_t = source.copy_struct(klass).with_context(|| format!("couldn't copy RClass_and_rb_classext_t at {:#x}", klass))?;
            if classext_classpath(&ext) != 0 {
                return Ok(ClassPath {
                    name: get_ruby_string(classext_classpath(&ext), source)?,
                    singleton,
                    permanent: ext.classext.permanent_classpath(),
                });
            };

            let path = rb_tmp_class_path(klass, source)?;
            let path_fallback = match path {
                // Qnil
                0x0f => {
                    format!("#<Class:{:#08x}>", klass)
                }
                // QFalse
                0x00 => {
                    format!("#<Module:{:#08x}>", klass)
                }
                _ => {
                    let path_str = get_ruby_string(path, source)?;
                    format!("#<{}:{:#08x}>", path_str, klass)
                }
            };

            Ok(ClassPath { name: path_fallback, singleton, permanent: false })
        }

        // Tries to copy https://github.com/ruby/ruby/blob/v3_3_0/vm_backtrace.c#L1772
        fn get_classpath<T>(
            cme: usize,
            source: &T,
        ) -> Result<ClassPath> where T: ProcessMemory {
            //https://github.com/ruby/ruby/blob/c149708018135595b2c19c5f74baf9475674f394/include/ruby/internal/value_type.h#L114¬
            const RUBY_T_CLASS: usize = 0x2;
            // https://github.com/ruby/ruby/blob/c149708018135595b2c19c5f74baf9475674f394/include/ruby/internal/value_type.h#L115C5-L115C74¬
            const RUBY_T_MODULE: usize = 0x3;
            //https://github.com/ruby/ruby/blob/c149708018135595b2c19c5f74baf9475674f394/include/ruby/internal/value_type.h#L138¬
            const RUBY_T_ICLASS: usize = 0x1c;
            // https://github.com/ruby/ruby/blob/c149708018135595b2c19c5f74baf9475674f394/include/ruby/internal/value_type.h#L142¬
            const RUBY_T_MASK: usize = 0x1f;

            const RUBY_FL_SINGLETON: usize = ruby_fl_type_RUBY_FL_SINGLETON as usize;

            // https://github.com/ruby/ruby/blob/7089a4e2d83a3cb1bc394c4ce3638cbc777f4cb9/include/ruby/internal/special_consts.h#L102
            const RUBY_IMMEDIATE_MASK: usize = 0x07;

            const RUBY_QNIL: usize = 0x04;

            let mut singleton = false;

            let imemo: rb_method_entry_struct = source.copy_struct(cme).with_context(|| format!("couldn't copy rb_method_entry_struct at {:#x}", cme))?;
            // Use defined_class for both iseq and C frames, like rb_profile_frame_classpath:
            // https://github.com/ruby/ruby/blob/v3_4_0/vm_backtrace.c#L1891
            let mut klass = imemo.defined_class;
            if klass == RUBY_QNIL {
                return Ok(ClassPath::unqualified())
            }
            let rbasic: RBasic = source.copy_struct(klass).with_context(|| format!("couldn't copy RBasic at {:#x}", klass))?;

            let class_flags = rbasic.flags;
            let class_mask = class_flags & RUBY_T_MASK;

            match class_mask {
                RUBY_T_ICLASS => {
                    // For iclass, get the classpath from the klass field
                    klass = rbasic.klass as usize;
                }
                _ => {
                    // Check if it's a singleton class
                    if class_flags & RUBY_FL_SINGLETON != 0 {
                        log::debug!("Got singleton class");
                        singleton = true;

                        let ext: RClass_and_rb_classext_t = source.copy_struct(klass).with_context(|| format!("couldn't copy RClass_and_rb_classext_t at {:#x}", klass))?;
                        klass = unsafe {
                            ext.classext.as_.singleton_class.attached_object as usize
                        };

                        let rbasic: RBasic = source.copy_struct(klass).with_context(|| format!("couldn't copy RBasic at {:#x}", klass))?;
                        let class_flags = rbasic.flags;
                        let class_mask = class_flags & RUBY_T_MASK;
                        if class_mask != RUBY_T_CLASS  && class_mask != RUBY_T_MODULE {
                            if (klass & RUBY_IMMEDIATE_MASK == 0) {
                                klass = rb_class_real(rbasic.klass, source)?;
                                let class_path = rb_class_path(klass, singleton, source)?;
                                // Ruby uses the object's address here. We use the class's address so that
                                // the same method on many objects doesn't become many different frames.
                                return Ok(ClassPath {
                                    name: format!("#<{}:{:#08x}>", class_path.name, klass),
                                    ..class_path
                                });
                            } else {
                                log::debug!("TODO: Immediate object case is unhandled!");
                            }
                        }
                    }
                }
            }

            if klass == 0 {
                return Err(anyhow::anyhow!("klass was empty"));
            }

            rb_class_path(klass, singleton, source)
        }

        // https://github.com/ruby/ruby/blob/v3_3_0/vm_backtrace.c#L1841
        pub fn profile_frame_full_label(
            class_path: &str,
            label: &str,
            base_label: &str,
            method_name: &str,
            singleton: bool,
        ) -> String {
            let qualified = qualified_method_name(class_path, method_name, singleton);

            if qualified.is_empty() || qualified == base_label {
                return label.to_string();
            }

            let label_length = label.len();
            let base_label_length = base_label.len();
            let mut prefix_len = label_length.saturating_sub(base_label_length);

            // Ensure prefix_len doesn't exceed label length (defensive programming)
            // Note: saturating_sub above already handles the < 0 case
            if prefix_len > label_length {
                prefix_len = label_length;
            }

            let profile_label = format!("{}{}", &label[..prefix_len], qualified);

            if profile_label.is_empty() {
                return String::new();
            }

            // Get the prefix from label and concatenate with qualified_method_name
            profile_label
        }
    )
);

macro_rules! iseq_body_3_3_0(
    () => (
        fn copy_iseq_body<T: ProcessMemory>(
            addr: usize,
            _pc: usize,
            source: &T,
        ) -> Result<(rb_iseq_constant_body, ())> {
            let body = source.copy_struct(addr)
                .context("couldn't copy rb_iseq_constant_body")?;
            Ok((body, ()))
        }

        fn copy_local_iseq_body<T: ProcessMemory>(
            body_addr: usize,
            body: &rb_iseq_constant_body,
            _layout: (),
            source: &T,
        ) -> Result<Option<rb_iseq_constant_body>> {
            if body.local_iseq.is_null() {
                return Ok(None);
            }
            let local_iseq: rb_iseq_t = source.copy_struct(body.local_iseq as usize)
                .context("couldn't read local iseq")?;
            if local_iseq.body.is_null() {
                return Ok(None);
            }
            if local_iseq.body as usize == body_addr {
                return Ok(Some(*body));
            }
            let local_body = source.copy_struct(local_iseq.body as usize)
                .context("couldn't copy local rb_iseq_constant_body")?;
            Ok(Some(local_body))
        }

        fn iseq_type(body: &rb_iseq_constant_body) -> rb_iseq_type {
            body.type_
        }

        fn iseq_size_fingerprint(body: &rb_iseq_constant_body) -> u32 {
            body.iseq_size
        }

        fn base_label_addr(
            body: &rb_iseq_constant_body,
            _local_body: Option<&rb_iseq_constant_body>,
        ) -> usize {
            body.location.base_label as usize
        }

        // Iseqs without a real path have nil in their pathobj instead
        fn no_realpath(_body: &rb_iseq_constant_body) -> bool {
            false
        }
    )
);

macro_rules! iseq_body_4_1_0(
    () => (
        /// Whether rb_iseq_constant_body starts with `jit_entry`. Ruby 4.1 moved that field to the
        /// front of the struct, and it only exists if ruby was built with YJIT or ZJIT, so every
        /// other field's offset depends on how the target was built. Our bindings include it.
        ///
        /// https://github.com/ruby/ruby/blob/v4_1_0/vm_core.h#L571
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub(crate) enum IseqBodyLayout {
            WithJitEntry,
            WithoutJitEntry,
        }

        const JIT_ENTRY_SIZE: usize = std::mem::size_of::<rb_jit_func_t>();
        const _: () = assert!(std::mem::offset_of!(rb_iseq_constant_body, jit_entry) == 0);
        const _: () = assert!(std::mem::offset_of!(rb_iseq_constant_body, iseq_encoded) == JIT_ENTRY_SIZE);

        fn copy_iseq_body_with_layout<T: ProcessMemory>(
            addr: usize,
            layout: IseqBodyLayout,
            source: &T,
        ) -> Result<rb_iseq_constant_body> {
            let missing = match layout {
                IseqBodyLayout::WithJitEntry => 0,
                IseqBodyLayout::WithoutJitEntry => JIT_ENTRY_SIZE,
            };
            let mut body = std::mem::MaybeUninit::<rb_iseq_constant_body>::zeroed();
            // Safety: the bytes are initialized, and every bit pattern is valid for the struct
            unsafe {
                let bytes = std::slice::from_raw_parts_mut(
                    body.as_mut_ptr() as *mut u8,
                    std::mem::size_of::<rb_iseq_constant_body>(),
                );
                source.read(addr, &mut bytes[missing..])
                    .context("couldn't copy rb_iseq_constant_body")?;
                Ok(body.assume_init())
            }
        }

        /// Copies the body of the iseq that `pc` is executing. The right layout is normally the one
        /// that puts iseq_encoded just before `pc`.
        pub(crate) fn copy_iseq_body<T: ProcessMemory>(
            addr: usize,
            pc: usize,
            source: &T,
        ) -> Result<(rb_iseq_constant_body, IseqBodyLayout)> {
            // Far longer than real iseqs, and far shorter than the distance to unrelated memory
            const MAX_ISEQ_BYTES: usize = 8 << 20;

            for layout in [IseqBodyLayout::WithJitEntry, IseqBodyLayout::WithoutJitEntry] {
                let body = match copy_iseq_body_with_layout(addr, layout, source) {
                    Ok(body) => body,
                    // The target's struct may be shorter than this layout and end right before
                    // unmapped memory, so try the shorter one before giving up
                    Err(_) if layout == IseqBodyLayout::WithJitEntry => continue,
                    Err(e) => return Err(e),
                };
                let start = body.iseq_encoded as usize;
                if start != 0 && pc >= start && pc - start <= MAX_ISEQ_BYTES {
                    return Ok((body, layout));
                }
            }
            // YJIT doesn't set pc when it pushes a frame, so it can be left over from an earlier frame.
            // Fall back to the layout that puts a string where the label belongs.
            for layout in [IseqBodyLayout::WithJitEntry, IseqBodyLayout::WithoutJitEntry] {
                if let Ok(body) = copy_iseq_body_with_layout(addr, layout, source) {
                    if is_string(body.location.label as usize, source) {
                        return Ok((body, layout));
                    }
                }
            }
            Err(crate::core::types::MemoryCopyError::Message(format!("program counter and iseq are out of sync")).into())
        }

        fn is_string<T: ProcessMemory>(addr: usize, source: &T) -> bool {
            const RUBY_T_STRING: usize = 0x5;
            const RUBY_T_MASK: usize = 0x1f;

            addr != 0
                && addr % std::mem::size_of::<usize>() == 0
                && source.copy_struct::<usize>(addr).map_or(false, |flags| flags & RUBY_T_MASK == RUBY_T_STRING)
        }

        /// Like ISEQ_LOCAL. Bodies that have a parent are followed by a rb_iseq_parent_link.
        /// https://github.com/ruby/ruby/blob/v4_1_0/vm_core.h#L673
        pub(crate) fn copy_local_iseq_body<T: ProcessMemory>(
            body_addr: usize,
            body: &rb_iseq_constant_body,
            layout: IseqBodyLayout,
            source: &T,
        ) -> Result<Option<rb_iseq_constant_body>> {
            if !body.has_parent() {
                return Ok(Some(*body));
            }
            let body_size = std::mem::size_of::<rb_iseq_constant_body>() - match layout {
                IseqBodyLayout::WithJitEntry => 0,
                IseqBodyLayout::WithoutJitEntry => JIT_ENTRY_SIZE,
            };
            let [_parent_iseq, local_iseq]: [usize; 2] = source.copy_struct(body_addr + body_size)
                .context("couldn't copy rb_iseq_parent_link")?;
            if local_iseq == 0 {
                return Ok(None);
            }
            let local_iseq: rb_iseq_struct = source.copy_struct(local_iseq)
                .context("couldn't read local iseq")?;
            if local_iseq.body.is_null() {
                return Ok(None);
            }
            if local_iseq.body as usize == body_addr {
                return Ok(Some(*body));
            }
            Ok(Some(copy_iseq_body_with_layout(local_iseq.body as usize, layout, source)?))
        }

        fn iseq_type(body: &rb_iseq_constant_body) -> rb_iseq_type {
            body.type_()
        }

        // Only good for telling iseqs apart. See iseq_size for the real size.
        fn iseq_size_fingerprint(body: &rb_iseq_constant_body) -> u32 {
            body.iseq_size_packed() as u32
        }

        /// The iseq's size in words, like iseq_body_iseq_size
        /// https://github.com/ruby/ruby/blob/v4_1_0/vm_core.h#L709
        fn iseq_size<T: ProcessMemory>(body: &rb_iseq_constant_body, source: &T) -> Result<usize> {
            if !body.sizes_overflowed() {
                return Ok(body.iseq_size_packed() as usize);
            }
            // The real sizes follow the variable data, and iseq_size is the first of them
            let size: u32 = source.copy_struct(body.variable as usize + std::mem::size_of::<rb_iseq_variable>())
                .context("couldn't copy rb_iseq_sizes")?;
            Ok(size as usize)
        }

        /// Ruby 4.1 no longer stores the base label; it's the label of the local iseq.
        /// https://github.com/ruby/ruby/blob/v4_1_0/iseq.c#L2218
        fn base_label_addr(
            body: &rb_iseq_constant_body,
            local_body: Option<&rb_iseq_constant_body>,
        ) -> usize {
            local_body.unwrap_or(body).location.label as usize
        }

        /// Whether the iseq has no real path, e.g. because it came from eval. As of Ruby 4.1, its
        /// pathobj is then a lone string, just like when the path and real path are the same.
        /// https://github.com/ruby/ruby/blob/v4.1.0/vm_core.h#L333
        fn no_realpath(body: &rb_iseq_constant_body) -> bool {
            body.no_realpath()
        }
    )
);

macro_rules! get_stack_frame_3_3_0(
    ($cfp_iseq:ident) => (
        fn iseq_fingerprint(body: &rb_iseq_constant_body) -> crate::core::types::IseqFingerprint {
            let range = &body.location.code_location;
            crate::core::types::IseqFingerprint {
                label_ptr: body.location.label as usize,
                pathobj_ptr: body.location.pathobj as usize,
                iseq_size: iseq_size_fingerprint(body),
                code_range: [
                    range.beg_pos.lineno,
                    range.beg_pos.column,
                    range.end_pos.lineno,
                    range.end_pos.column,
                ],
            }
        }

        fn get_stack_frame<T>(
            iseq_struct: &rb_iseq_struct,
            cfp: &rb_control_frame_t,
            source: &T,
            cache: &mut crate::core::types::StackScannerCache,
        ) -> Result<StackFrame> where T: ProcessMemory {
            let cme = locate_method_entry(&cfp.ep, source)?;
            let imemo: Option<rb_method_entry_struct> = if cme != 0 {
                Some(source.copy_struct(cme).with_context(|| format!("couldn't copy rb_method_entry_struct at {:#x}", cme))?)
            } else {
                None
            };

            let method = imemo.map_or(MethodKey::default(), |m| MethodKey {
                entry: cme,
                definition: m.def as usize,
                defined_class: m.defined_class as usize,
            });
            let frame_key = (cfp.$cfp_iseq as usize, method);
            if let Some(cached) = cache.frame(&frame_key) {
                if cached.body_ptr == iseq_struct.body as usize {
                    let (body, _) = copy_iseq_body(cached.body_ptr, cfp.pc as usize, source)?;
                    if cached.fingerprint == iseq_fingerprint(&body) {
                        return Ok(StackFrame{
                            name: cached.name,
                            relative_path: cached.relative_path,
                            absolute_path: cached.absolute_path,
                            lineno: match get_lineno(&body, cfp, source) {
                                Ok(lineno) => Some(lineno),
                                Err(e) => {
                                    warn!("couldn't get lineno: {}", e);
                                    None
                                },
                            }
                        });
                    }
                }
            }

            let mut class_path = ClassPath::unqualified();
            let iseq = if let Some(imemo) = imemo {
                let method_type = source.copy(imemo.def as usize, 1).with_context(|| format!("couldn't copy method definition type at {:#x}", imemo.def as usize))?;
                // https://github.com/ruby/ruby/blob/v3_3_0/internal/imemo.h#L21
                let method_type = method_type[0] & 0xf;
                // https://github.com/ruby/ruby/blob/v3_3_0/method.h#L110
                if method_type == 0 {
                    class_path = match cache.classpath(&method) {
                        Some(cached) => cached,
                        None => {
                            let path = get_classpath(cme, source)?;
                            cache.store_classpath(method, &path);
                            path
                        }
                    };
                    let method_def: rb_method_definition_struct = source.copy_struct(imemo.def as usize).with_context(|| format!("couldn't copy rb_method_definition_struct at {:#x}", imemo.def as usize))?;
                    let iseq: rb_iseq_struct = unsafe {
                        source.copy_struct(method_def.body.iseq.iseqptr as usize).context("")?
                    };
                    iseq
                } else {
                    *iseq_struct
                }
            } else {
                *iseq_struct
            };
            if iseq.body.is_null() {
                return Err(format_err!("iseq body is null"));
            }
            let (body, layout) = copy_iseq_body(iseq.body as usize, cfp.pc as usize, source)?;
            let rstring: RString = source.copy_struct(body.location.label as usize)
                .context("couldn't copy RString")?;

            // https://github.com/ruby/ruby/blob/v3_3_0/vm_backtrace.c#L1801 calls
            // https://github.com/ruby/ruby/blob/v3_3_0/iseq.c#L1234
            let local_body = copy_local_iseq_body(iseq.body as usize, &body, layout, source)?;
            let method_name = match &local_body {
                Some(local_body) if iseq_type(local_body) == rb_iseq_type_ISEQ_TYPE_METHOD => {
                    get_ruby_string(base_label_addr(local_body, Some(local_body)), source)?
                }
                _ => "".to_string(),
            };
            let mut paths = get_ruby_string_array(
                body.location.pathobj as usize,
                rstring.basic.klass as usize,
                source
            ).unwrap_or_else(|_| super::FramePaths {
                relative: "FAILED".to_string(),
                absolute: Some("FAILED".to_string()),
                complete: false,
            });
            if no_realpath(&body) {
                paths.absolute = None;
            }

            let label = get_ruby_string(body.location.label as usize, source)?;
            let base_label = get_ruby_string(base_label_addr(&body, local_body.as_ref()), source)?;
            let full_label = profile_frame_full_label(&class_path.name, &label, &base_label, &method_name, class_path.singleton);

            if paths.complete && class_path.permanent {
                cache.store_frame(frame_key, crate::core::types::CachedFrameInfo{
                    name: full_label.clone(),
                    relative_path: paths.relative.clone(),
                    absolute_path: paths.absolute.clone(),
                    body_ptr: iseq.body as usize,
                    fingerprint: iseq_fingerprint(&body),
                });
            }

            Ok(StackFrame{
                name: full_label,
                relative_path: paths.relative,
                absolute_path: paths.absolute,
                lineno: match get_lineno(&body, cfp, source) {
                    Ok(lineno) => Some(lineno),
                    Err(e) => {
                        warn!("couldn't get lineno: {}", e);
                        None
                    },
                }
            })
        }
    )
);

macro_rules! get_pos(
    ($iseq_type:ident) => (
        /// The index of the instruction that `cfp.pc` is in, counted in VALUE-sized words like
        /// ruby's `pc - iseq_encoded`
        fn get_pos(iseq_struct: &$iseq_type, cfp: &rb_control_frame_t) -> Result<usize> {
            let pc = cfp.pc as usize;
            let start = iseq_struct.iseq_encoded as usize;
            if pc < start || (pc - start) % std::mem::size_of::<VALUE>() != 0 {
                return Err(crate::core::types::MemoryCopyError::Message(format!("program counter and iseq are out of sync")).into());
            }
            let mut pos = (pc - start) / std::mem::size_of::<VALUE>();
            // pc points at the next instruction, so step back into the current one
            if pos != 0 {
                pos -= 1;
            }
            Ok(pos)
        }
    )
);

macro_rules! get_lineno_1_9_0(
    () => (
        fn get_lineno<T>(
            iseq_struct: &rb_iseq_struct,
            cfp: &rb_control_frame_t,
            source: &T,
        ) -> Result<usize> where T: ProcessMemory {
            let pos = get_pos(iseq_struct, cfp)?;
            let t_size = iseq_struct.insn_info_size as usize;
            if t_size == 0 {
                Err(format_err!("line number is not available"))
            } else if t_size == 1 {
                let table: [iseq_insn_info_entry; 1] = source.copy_struct(iseq_struct.insn_info_table as usize)
                    .context("couldn't copy instruction table")?;
                Ok(table[0].line_no as usize)
            } else {
                let table: Vec<iseq_insn_info_entry> = source.copy_vec(iseq_struct.insn_info_table as usize, t_size as usize)
                    .context("couldn't copy instruction table")?;
                // Start at 1 like ruby does, so a pc before the first entry can't index table[-1]
                // https://github.com/ruby/ruby/blob/v2_5_0/iseq.c#L1318
                for i in 1..t_size {
                    if pos == table[i].position as usize {
                        return Ok(table[i].line_no as usize)
                    } else if table[i].position as usize > pos {
                        return Ok(table[i-1].line_no as usize)
                    }
                }
                Ok(table[t_size-1].line_no as usize)
            }
        }
    )
);

macro_rules! get_lineno_2_0_0(
    () => (
        fn get_lineno<T>(
            iseq_struct: &rb_iseq_struct,
            cfp: &rb_control_frame_t,
            source: &T,
        ) -> Result<usize> where T: ProcessMemory {
            let pos = get_pos(iseq_struct, cfp)?;
            let t_size = iseq_struct.line_info_size as usize;
            if t_size == 0 {
                Err(format_err!("line number is not available"))
            } else if t_size == 1 {
                let table: [iseq_line_info_entry; 1] = source.copy_struct(iseq_struct.line_info_table as usize)
                    .context("couldn't copy instruction table")?;
                Ok(table[0].line_no as usize)
            } else {
                let table: Vec<iseq_line_info_entry> = source.copy_vec(iseq_struct.line_info_table as usize, t_size as usize)
                    .context("couldn't copy instruction table")?;
                // Start at 1 like ruby does, so a pc before the first entry can't index table[-1]
                // https://github.com/ruby/ruby/blob/v2_5_0/iseq.c#L1318
                for i in 1..t_size {
                    if pos == table[i].position as usize {
                        return Ok(table[i].line_no as usize)
                    } else if table[i].position as usize > pos {
                        return Ok(table[i-1].line_no as usize)
                    }
                }
                Ok(table[t_size-1].line_no as usize)
            }
        }
    )
);

macro_rules! get_lineno_2_3_0(
    () => (
        pub(crate) fn get_lineno<T>(
            iseq_struct: &rb_iseq_constant_body,
            cfp: &rb_control_frame_t,
            source: &T,
        ) -> Result<usize> where T: ProcessMemory {
            let pos = get_pos(iseq_struct, cfp)?;
            let t_size = iseq_struct.line_info_size as usize;
            if t_size == 0 {
                Err(format_err!("line number is not available"))
            } else if t_size == 1 {
                let table: [iseq_line_info_entry; 1] = source.copy_struct(iseq_struct.line_info_table as usize)
                    .context("couldn't copy instruction table")?;
                Ok(table[0].line_no as usize)
            } else {
                let table: Vec<iseq_line_info_entry> = source.copy_vec(iseq_struct.line_info_table as usize, t_size as usize)
                    .context("couldn't copy instruction table")?;
                // Start at 1 like ruby does, so a pc before the first entry can't index table[-1]
                // https://github.com/ruby/ruby/blob/v2_5_0/iseq.c#L1318
                for i in 1..t_size {
                    if pos == table[i].position as usize {
                        return Ok(table[i].line_no as usize)
                    } else if table[i].position as usize > pos {
                        return Ok(table[i-1].line_no as usize)
                    }
                }
                Ok(table[t_size-1].line_no as usize)
            }
        }
    )
);

macro_rules! get_lineno_2_5_0(
    () => (
        pub(crate) fn get_lineno<T>(
            iseq_struct: &rb_iseq_constant_body,
            cfp: &rb_control_frame_t,
            source: &T,
        ) -> Result<usize> where T: ProcessMemory {
            let pos = get_pos(iseq_struct, cfp)?;
            let t_size = iseq_struct.insns_info_size as usize;
            if t_size == 0 {
                Err(format_err!("line number is not available"))
            } else if t_size == 1 {
                let table: [iseq_insn_info_entry; 1] = source.copy_struct(iseq_struct.insns_info as usize)
                    .context("couldn't copy instruction table")?;
                Ok(table[0].line_no as usize)
            } else {
                let table: Vec<iseq_insn_info_entry> = source.copy_vec(iseq_struct.insns_info as usize, t_size as usize)
                    .context("couldn't copy instruction table")?;
                // Start at 1 like ruby does, so a pc before the first entry can't index table[-1]
                // https://github.com/ruby/ruby/blob/v2_5_0/iseq.c#L1318
                for i in 1..t_size {
                    if pos == table[i].position as usize {
                        return Ok(table[i].line_no as usize)
                    } else if table[i].position as usize > pos {
                        return Ok(table[i-1].line_no as usize)
                    }
                }
                Ok(table[t_size-1].line_no as usize)
            }
        }
    )
);

macro_rules! get_lineno_2_6_0(
    () => (
        // Port of calc_pos and get_insn_info_succinct_bitvector
        // https://github.com/ruby/ruby/blob/v3_4_0/vm_backtrace.c#L38
        // https://github.com/ruby/ruby/blob/v3_4_0/iseq.c#L2211
        pub(crate) fn get_lineno<T>(
            iseq_struct: &rb_iseq_constant_body,
            cfp: &rb_control_frame_t,
            source: &T,
        ) -> Result<usize> where T: ProcessMemory {
            let t_size = iseq_struct.insns_info.size as usize;
            let index = match t_size {
                0 => return Err(format_err!("line number is not available")),
                1 => 0,
                _ => {
                    let pos = get_pos(iseq_struct, cfp)?;
                    // Positions past the end would read past the end of succ_index_table
                    if pos >= iseq_struct.iseq_size as usize {
                        return Err(format_err!("program counter is past the end of the iseq"));
                    }

                    let table = iseq_struct.insns_info.succ_index_table as usize;
                    if table == 0 {
                        return Err(format_err!("instruction position table is missing"));
                    }
                    let rank = crate::core::ruby_version::succ_index_table::lookup(table, pos, source)
                        .with_context(|| format!("couldn't look up position {} in succ_index_table at {:#x}", pos, table))?;
                    if rank == 0 || rank > t_size {
                        return Err(format_err!("line table index {} is out of range for {} entries", rank, t_size));
                    }
                    rank - 1
                }
            };
            let entry_addr = iseq_struct.insns_info.body as usize + index * std::mem::size_of::<iseq_insn_info_entry>();
            let entry: iseq_insn_info_entry = source.copy_struct(entry_addr)
                .with_context(|| format!("couldn't copy iseq_insn_info_entry at {:#x}", entry_addr))?;
            Ok(entry.line_no as usize)
        }
    )
);

macro_rules! get_lineno_4_1_0(
    () => (
        // Port of calc_pos and rb_iseq_previous_lineno
        // https://github.com/ruby/ruby/blob/v4_1_0/vm_backtrace.c#L42
        // https://github.com/ruby/ruby/blob/v4_1_0/iseq.c#L3095
        pub(crate) fn get_lineno<T>(
            iseq_struct: &rb_iseq_constant_body,
            cfp: &rb_control_frame_t,
            source: &T,
        ) -> Result<usize> where T: ProcessMemory {
            let size = iseq_size(iseq_struct, source)?;
            let start = iseq_struct.iseq_encoded as usize;
            // Index of the instruction being executed. Validates pc.
            let pos = get_pos(iseq_struct, cfp)?;
            if pos >= size {
                return Err(format_err!("program counter is past the end of the iseq"));
            }

            if iseq_struct.insns_info_packed() {
                // Each instruction's slot holds, in its top 16 bits, the line of the instruction
                // before it, relative to first_lineno. The last instruction's line is in slot 0.
                // https://github.com/ruby/ruby/blob/v4_1_0/vm_core.h#L473
                let first_lineno = iseq_struct.location.first_lineno as i64;
                let next = (cfp.pc as usize - start) / std::mem::size_of::<VALUE>();
                let lineno = if next == 0 {
                    // Nothing has executed yet. Finding the first instruction's line would mean
                    // decoding it to get its length, so settle for where the iseq starts.
                    first_lineno
                } else {
                    let slot_addr = start + (next % size) * std::mem::size_of::<VALUE>();
                    let slot: u64 = source.copy_struct(slot_addr)
                        .with_context(|| format!("couldn't copy instruction at {:#x}", slot_addr))?;
                    first_lineno + (slot as i64 >> 48)
                };
                return usize::try_from(lineno).context("line number is negative");
            }

            // struct iseq_insn_info is followed by its entries, the node ids, and then (aligned to
            // 8 bytes) the succ_index_table
            // https://github.com/ruby/ruby/blob/v4_1_0/iseq.c#L1269
            let info_addr = unsafe { iseq_struct.insns_info.info as usize };
            if info_addr == 0 {
                return Err(format_err!("line number is not available"));
            }
            let [t_size, node_ids_size]: [u32; 2] = source.copy_struct(info_addr)
                .with_context(|| format!("couldn't copy iseq_insn_info at {:#x}", info_addr))?;
            let (t_size, node_ids_size) = (t_size as usize, node_ids_size as usize);
            let entries_addr = info_addr + std::mem::size_of::<[u32; 2]>();
            let entry_size = std::mem::size_of::<iseq_insn_info_entry>();
            let index = match t_size {
                0 => return Err(format_err!("line number is not available")),
                1 => 0,
                _ => {
                    let table_offset = (entries_addr - info_addr) + t_size * entry_size + node_ids_size;
                    let table = info_addr + table_offset.next_multiple_of(std::mem::size_of::<u64>());
                    let rank = crate::core::ruby_version::succ_index_table::lookup(table, pos, source)
                        .with_context(|| format!("couldn't look up position {} in succ_index_table at {:#x}", pos, table))?;
                    if rank == 0 || rank > t_size {
                        return Err(format_err!("line table index {} is out of range for {} entries", rank, t_size));
                    }
                    rank - 1
                }
            };
            let entry_addr = entries_addr + index * entry_size;
            let entry: iseq_insn_info_entry = source.copy_struct(entry_addr)
                .with_context(|| format!("couldn't copy iseq_insn_info_entry at {:#x}", entry_addr))?;
            Ok(entry.line_no as usize)
        }
    )
);

macro_rules! get_cfps_4_1_0(
    () => (
        get_cfps!(copy_raw_cfps);

        fn get_cfps<T: ProcessMemory>(
            cfp_address: usize,
            stack_base: usize,
            source: &T
        ) -> Result<Vec<rb_control_frame_t>> {
            let mut cfps = copy_raw_cfps(cfp_address, stack_base, source)?;
            for cfp in cfps.iter_mut() {
                if let Some((pc, iseq)) = zjit_frame(cfp.jit_return as usize, source) {
                    cfp.pc = pc as *const _;
                    cfp._iseq = iseq as *const _;
                }
            }
            Ok(cfps)
        }

        /// Returns the pc and iseq of a frame that was pushed by ZJIT, which keeps them in its own
        /// zjit_jit_frame_t and leaves stale values in the control frame. jit_return points just
        /// past a native stack slot holding the address of that struct.
        ///
        /// YJIT also uses jit_return, but for a code address. We can't tell which JIT is active
        /// from here, so check that we end up at an iseq.
        ///
        /// https://github.com/ruby/ruby/blob/v4_1_0/zjit.h#L107
        pub(crate) fn zjit_frame<T: ProcessMemory>(jit_return: usize, source: &T) -> Option<(usize, usize)> {
            const RUBY_T_IMEMO: usize = 0x1a;
            const RUBY_T_MASK: usize = 0x1f;
            const IMEMO_MASK: usize = 0x1f;
            const WORD: usize = std::mem::size_of::<usize>();

            // Zero for interpreter frames, and 1 (ZJIT_JIT_RETURN_C_FRAME) for C frames
            if jit_return < WORD || jit_return % WORD != 0 {
                return None;
            }
            let jit_frame: usize = source.copy_struct(jit_return - WORD).ok()?;
            if jit_frame == 0 || jit_frame % WORD != 0 {
                return None;
            }
            let [pc, iseq]: [usize; 2] = source.copy_struct(jit_frame).ok()?;
            if pc == 0 || iseq == 0 || iseq % WORD != 0 {
                return None;
            }
            let flags: usize = source.copy_struct(iseq).ok()?;
            let imemo_type = (flags >> ruby_fl_type_RUBY_FL_USHIFT) & IMEMO_MASK;
            if flags & RUBY_T_MASK != RUBY_T_IMEMO || imemo_type != imemo_type_imemo_iseq as usize {
                return None;
            }
            Some((pc, iseq))
        }
    )
);

macro_rules! get_cfps(
    () => (
        get_cfps!(get_cfps);
    );
    ($name:ident) => (
        fn $name<T>(
            cfp_address: usize,
            stack_base: usize,
            source: &T
        ) -> Result<Vec<rb_control_frame_t>> where T: ProcessMemory {
            // If we fail these safety checks, it probably means we've hit some kind of
            // race condition. Return an error so that we can try again.
            if (stack_base as usize) <= cfp_address {
                return Err(crate::core::types::MemoryCopyError::Message(format!("stack base and cfp address out of sync. stack base: {:x}, cfp address: {:x}", stack_base as usize, cfp_address)).into());
            }
            let cfp_size = (stack_base as usize - cfp_address) as usize / std::mem::size_of::<rb_control_frame_t>();
            if cfp_size > 1_000_000 {
                return Err(crate::core::types::MemoryCopyError::Message(format!("invalid cfp vector length: {}", cfp_size)).into());
            }

            source.copy_vec(cfp_address, cfp_size).context("couldn't copy cfp vector")
        }
    )
);

macro_rules! get_cfunc_name_unsupported(
    () => (
        fn ruby_frame_cfunc<T>(
            _cfp: &rb_control_frame_t,
            _source: &T
        ) -> Result<bool> where T: ProcessMemory {
            Ok(false)
        }

        fn get_cfunc_name<T: ProcessMemory>(_cfp: &rb_control_frame_t, _global_symbols_address: usize, _source: &T, _pid: Pid, _cache: &mut crate::core::types::StackScannerCache) -> Result<String> {
            return Err(format_err!("C function resolution is not supported for this version of Ruby").into());
        }
    )
);

macro_rules! get_symbol_string_2_6_0(
    () => (
        /// Returns the address of the RString for a method ID
        fn get_symbol_string<T: ProcessMemory>(
            global_symbols_address: usize,
            method_id: usize,
            source: &T,
        ) -> Result<usize> {
            #[allow(non_camel_case_types)]
            type rb_id_serial_t = u32;

            // Declared in symbol.c prior to ruby 2.7.0, so not accessible by bindgen
            #[allow(non_camel_case_types)]
            #[repr(C)]
            #[derive(Debug, Copy, Clone)]
            struct rb_symbols_t {
                last_id: rb_id_serial_t,
                str_sym: *mut st_table,
                ids: VALUE,
                dsymbol_fstr_hash: VALUE,
            }

            let global_symbols: rb_symbols_t = source.copy_struct(global_symbols_address as usize).with_context(|| format!("couldn't copy rb_symbols_t at {:#x}", global_symbols_address as usize))?;

            // rb_id_to_serial
            let mut serial = method_id;
            if method_id > ruby_method_ids_tLAST_OP_ID as usize {
                serial = method_id >> ruby_id_types_RUBY_ID_SCOPE_SHIFT;
            }

            if serial > global_symbols.last_id as usize {
                return Err(format_err!("Invalid method ID").into());
            }

            // ID_ENTRY_UNIT is defined in symbol.c, so not accessible by bindgen
            let id_entry_unit = 512;
            let idx = serial / id_entry_unit;
            let ids: RArray = source.copy_struct(global_symbols.ids as usize).with_context(|| format!("couldn't copy RArray of symbol ids at {:#x}", global_symbols.ids as usize))?;
            let flags = ids.basic.flags as usize;

            // string2cstring
            let mut ids_ptr = unsafe { ids.as_.heap.ptr as usize };
            let mut ids_len = unsafe { ids.as_.heap.len as usize };
            if (flags & ruby_fl_type_RUBY_FL_USER1 as usize) > 0 {
                ids_ptr = unsafe { ids.as_.ary[0] as usize };
                ids_len = (flags & (ruby_fl_type_RUBY_FL_USER3|ruby_fl_type_RUBY_FL_USER4|ruby_fl_type_RUBY_FL_USER5|ruby_fl_type_RUBY_FL_USER6|ruby_fl_type_RUBY_FL_USER7|ruby_fl_type_RUBY_FL_USER8|ruby_fl_type_RUBY_FL_USER9) as usize) >> (ruby_fl_type_RUBY_FL_USHIFT+3);
            }
            if idx >= ids_len {
                return Err(format_err!("Invalid index in IDs array").into());
            }

            // ids is an array of pointers to RArray. First jump to the right index to get the
            // pointer, then copy the _pointer_ into our memory space, and then finally copy the
            // pointed-to array into our memory space
            let array_remote_ptr = (ids_ptr as usize) + (idx as usize) * std::mem::size_of::<usize>();
            let array_ptr: usize = source.copy_struct(array_remote_ptr).with_context(|| format!("couldn't copy symbol id array pointer at {:#x}", array_remote_ptr))?;
            let array: RArray = source.copy_struct(array_ptr).with_context(|| format!("couldn't copy RArray of symbol ids at {:#x}", array_ptr))?;

            let mut array_ptr = unsafe { array.as_.heap.ptr };
            let flags = array.basic.flags as usize;
            if (flags & ruby_fl_type_RUBY_FL_USER1 as usize) > 0 {
                array_ptr = unsafe { &ids.as_.ary[0] };
            }

            let offset = (serial % 512) * 2;
            let rstring_remote_ptr = (array_ptr as usize) + offset * std::mem::size_of::<usize>();
            let rstring_ptr: usize = source.copy_struct(rstring_remote_ptr as usize).with_context(|| format!("couldn't copy RString pointer at {:#x}", rstring_remote_ptr as usize))?;
            Ok(rstring_ptr)
        }
    )
);

macro_rules! get_symbol_string_4_1_0(
    () => (
        /// Returns the address of the RString for a method ID. As of Ruby 4.1, the symbol table is
        /// a directory of 512-entry buckets, each wrapped in a TypedData object.
        ///
        /// https://github.com/ruby/ruby/blob/v4_1_0/symbol.c#L877
        pub(crate) fn get_symbol_string<T: ProcessMemory>(
            global_symbols_address: usize,
            method_id: usize,
            source: &T,
        ) -> Result<usize> {
            const ID_ENTRY_UNIT: usize = 512;

            // These are declared in symbol.c and darray.h, so not accessible by bindgen
            #[repr(C)]
            #[derive(Copy, Clone)]
            struct Symbols {
                next_id: u32,
                sym_set: VALUE,
                ids: VALUE,
            }
            #[repr(C)]
            #[derive(Copy, Clone)]
            struct IdEntryDir {
                capa: std::os::raw::c_long,
                entries: usize,
            }
            #[repr(C)]
            #[derive(Copy, Clone)]
            struct SymIdEntry {
                sym: VALUE,
                str_: VALUE,
            }
            // struct rb_darray_meta: size and capa
            const DARRAY_META_SIZE: usize = 2 * std::mem::size_of::<usize>();

            #[repr(C)]
            #[derive(Copy, Clone)]
            struct RTypedData {
                basic: RBasic,
                fields_obj: VALUE,
                type_: VALUE,
                data: usize,
            }
            fn typed_data<T: ProcessMemory>(addr: usize, source: &T) -> Result<usize> {
                let object: RTypedData = source.copy_struct(addr)
                    .with_context(|| format!("couldn't copy RTypedData at {:#x}", addr))?;
                Ok(object.data)
            }

            let symbols: Symbols = source.copy_struct(global_symbols_address)
                .with_context(|| format!("couldn't copy rb_symbols_t at {:#x}", global_symbols_address))?;

            // rb_id_to_serial
            let mut serial = method_id;
            if method_id > ruby_method_ids_tLAST_OP_ID as usize {
                serial = method_id >> ruby_id_types_RUBY_ID_SCOPE_SHIFT;
            }
            if serial == 0 || serial >= symbols.next_id as usize {
                return Err(format_err!("Invalid method ID"));
            }

            let dir: IdEntryDir = source.copy_struct(typed_data(symbols.ids as usize, source)?)
                .context("couldn't copy symbol ID directory")?;
            let idx = serial / ID_ENTRY_UNIT;
            if idx >= dir.capa as usize {
                return Err(format_err!("Invalid index in symbol ID directory"));
            }
            let bucket: usize = source.copy_struct(dir.entries + idx * std::mem::size_of::<VALUE>())
                .context("couldn't copy symbol ID bucket pointer")?;
            if bucket == 0 {
                return Err(format_err!("Symbol ID bucket is empty"));
            }
            let entry_addr = typed_data(bucket, source)?
                + DARRAY_META_SIZE
                + (serial % ID_ENTRY_UNIT) * std::mem::size_of::<SymIdEntry>();
            let entry: SymIdEntry = source.copy_struct(entry_addr)
                .with_context(|| format!("couldn't copy symbol ID entry at {:#x}", entry_addr))?;
            Ok(entry.str_ as usize)
        }
    )
);

macro_rules! get_cfunc_name(
    () => (
        get_cfunc_name!(0x0f);
        get_symbol_string_2_6_0!();
    );
    ($imemo_mask:literal) => (

        fn ruby_frame_cfunc<T>(
            cfp: &rb_control_frame_t,
            source: &T
        ) -> Result<bool> where T: ProcessMemory {
            let frame_flag: usize = unsafe {
                source.copy_struct(cfp.ep.offset(0) as usize).with_context(|| format!("couldn't copy frame flag at {:#x}", cfp.ep.offset(0) as usize))?
            };
            const VM_FRAME_MAGIC_CFUNC: usize = 0x55550001;
            const VM_FRAME_MAGIC_MASK: usize = 0x7fff0001;

            Ok((frame_flag & VM_FRAME_MAGIC_MASK) == VM_FRAME_MAGIC_CFUNC)
        }

        // https://github.com/ruby/ruby/blob/v3_3_0/vm_backtrace.c#L1813
        pub fn qualified_method_name(class_path: &str, method_name: &str, singleton: bool) -> String {
            if method_name.is_empty() {
                return method_name.to_string();
            }

            if !class_path.is_empty() {
                let join_char = if singleton { "." } else { "#" };
                return format!("{}{}{}", class_path, join_char, method_name);
            }

            method_name.to_string()
        }

        // Like rb_vm_frame_method_entry, but only checks the frame's own env
        // https://github.com/ruby/ruby/blob/v3_3_0/vm_insnhelper.c#L733
        //
        // Ruby walks from a block's env up to its method's env, so rb_profile_frames names a
        // block frame after its method. Checking only the frame's own env keeps labels like
        // "block in foo" and keeps the frame's own iseq for line numbers. A method's env is
        // local, so it never walks, and its slot may hold an svar wrapping the method entry
        // once the method uses $~ or $_.
        pub(crate) fn locate_method_entry<T>(
            ep: &*const usize,
            source: &T,
        ) -> Result<usize> where T: ProcessMemory {
            let me_cref_addr = unsafe { ep.offset(-2) } as usize;
            let env_me_cref: usize = source.copy_struct(me_cref_addr)
                .with_context(|| format!("couldn't copy env me_cref at {:#x}", me_cref_addr))?;
            check_method_entry(env_me_cref, true, source)
        }

        // tries to mimic https://github.com/ruby/ruby/blob/v3_3_0/vm_insnhelper.c#L707
        fn check_method_entry<T: ProcessMemory>(
            raw_imemo: usize,
            can_be_svar: bool,
            source: &T
        ) -> Result<usize> {
            //https://github.com/ruby/ruby/blob/v3_4_5/internal/imemo.h#L21
            const IMEMO_MASK: usize = $imemo_mask;
            if raw_imemo == 0 {
                return Ok(0);
            }
            let imemo: rb_method_entry_struct = source.copy_struct(raw_imemo).with_context(|| format!("couldn't copy rb_method_entry_struct at {:#x}", raw_imemo))?;

            // These type constants are defined in ruby's internal/imemo.h
            #[allow(non_upper_case_globals)]
            match ((imemo.flags >> ruby_fl_type_RUBY_FL_USHIFT) & IMEMO_MASK) as u32 {
                imemo_type_imemo_ment => Ok(raw_imemo),
                imemo_type_imemo_svar => {
                    if can_be_svar {
                        let svar: vm_svar = source.copy_struct(raw_imemo).with_context(|| format!("couldn't copy vm_svar at {:#x}", raw_imemo))?;
                        check_method_entry(svar.cref_or_me as usize, false, source)
                    } else {
                        Ok(0)
                    }
                },
                _ => Ok(0)
            }
        }

        // we should read that here and return the qualified name
        fn get_cfunc_name<T: ProcessMemory>(
            cfp: &rb_control_frame_t,
            global_symbols_address: usize,
            source: &T,
            _pid: Pid,
            cache: &mut crate::core::types::StackScannerCache,
        ) -> Result<String> {
            const IMEMO_MASK: usize = $imemo_mask;

            let cme = locate_method_entry(&cfp.ep, source)?;

            let imemo: rb_method_entry_struct = source.copy_struct(cme).with_context(|| format!("couldn't copy rb_method_entry_struct at {:#x}", cme))?;
            if imemo.def.is_null() {
                return Err(format_err!("No method definition").into());
            }


            let ttype = ((imemo.flags >> ruby_fl_type_RUBY_FL_USHIFT) & IMEMO_MASK) as usize;
            if ttype != imemo_type_imemo_ment as usize {
                return Err(format_err!("Not a method entry").into());
            }

            let def: rb_method_definition_struct = source.copy_struct(imemo.def as usize).with_context(|| format!("couldn't copy rb_method_definition_struct at {:#x}", imemo.def as usize))?;
            let method_id = def.original_id as usize;

            let method = MethodKey {
                entry: cme,
                definition: imemo.def as usize,
                defined_class: imemo.defined_class as usize,
            };
            let cache_key = (method, method_id);
            if let Some(name) = cache.cfunc_name(&cache_key) {
                return Ok(name);
            }

            let rstring_ptr = get_symbol_string(global_symbols_address, method_id, source)?;
            let method_name = get_ruby_string(rstring_ptr, source)?;
            let Ok(class_path) = get_classpath(cme, source) else {
                return Ok(method_name);
            };
            let qualified_name = qualified_method_name(&class_path.name, &method_name, class_path.singleton);
            if class_path.permanent {
                cache.store_cfunc_name(cache_key, &qualified_name);
            }
            Ok(qualified_name)
        }
    )
);

ruby_version_v_1_9_1!(ruby_1_9_1_0);
ruby_version_v_1_9_2_to_3!(ruby_1_9_2_0);
ruby_version_v_1_9_2_to_3!(ruby_1_9_3_0);
ruby_version_v_2_0_to_2_2!(ruby_2_0_0_0);
ruby_version_v_2_0_to_2_2!(ruby_2_1_0);
ruby_version_v_2_0_to_2_2!(ruby_2_1_1);
ruby_version_v_2_0_to_2_2!(ruby_2_1_2);
ruby_version_v_2_0_to_2_2!(ruby_2_1_3);
ruby_version_v_2_0_to_2_2!(ruby_2_1_4);
ruby_version_v_2_0_to_2_2!(ruby_2_1_5);
ruby_version_v_2_0_to_2_2!(ruby_2_1_6);
ruby_version_v_2_0_to_2_2!(ruby_2_1_7);
ruby_version_v_2_0_to_2_2!(ruby_2_1_8);
ruby_version_v_2_0_to_2_2!(ruby_2_1_9);
ruby_version_v_2_0_to_2_2!(ruby_2_1_10);
ruby_version_v_2_0_to_2_2!(ruby_2_2_0);
ruby_version_v_2_0_to_2_2!(ruby_2_2_1);
ruby_version_v_2_0_to_2_2!(ruby_2_2_2);
ruby_version_v_2_0_to_2_2!(ruby_2_2_3);
ruby_version_v_2_0_to_2_2!(ruby_2_2_4);
ruby_version_v_2_0_to_2_2!(ruby_2_2_5);
ruby_version_v_2_0_to_2_2!(ruby_2_2_6);
ruby_version_v_2_0_to_2_2!(ruby_2_2_7);
ruby_version_v_2_0_to_2_2!(ruby_2_2_8);
ruby_version_v_2_0_to_2_2!(ruby_2_2_9);
ruby_version_v_2_0_to_2_2!(ruby_2_2_10);
ruby_version_v_2_3_to_2_4!(ruby_2_3_0);
ruby_version_v_2_3_to_2_4!(ruby_2_3_1);
ruby_version_v_2_3_to_2_4!(ruby_2_3_2);
ruby_version_v_2_3_to_2_4!(ruby_2_3_3);
ruby_version_v_2_3_to_2_4!(ruby_2_3_4);
ruby_version_v_2_3_to_2_4!(ruby_2_3_5);
ruby_version_v_2_3_to_2_4!(ruby_2_3_6);
ruby_version_v_2_3_to_2_4!(ruby_2_3_7);
ruby_version_v_2_3_to_2_4!(ruby_2_3_8);
ruby_version_v_2_3_to_2_4!(ruby_2_4_0);
ruby_version_v_2_3_to_2_4!(ruby_2_4_1);
ruby_version_v_2_3_to_2_4!(ruby_2_4_2);
ruby_version_v_2_3_to_2_4!(ruby_2_4_3);
ruby_version_v_2_3_to_2_4!(ruby_2_4_4);
ruby_version_v_2_3_to_2_4!(ruby_2_4_5);
ruby_version_v_2_3_to_2_4!(ruby_2_4_6);
ruby_version_v_2_3_to_2_4!(ruby_2_4_7);
ruby_version_v_2_3_to_2_4!(ruby_2_4_8);
ruby_version_v_2_3_to_2_4!(ruby_2_4_9);
ruby_version_v_2_3_to_2_4!(ruby_2_4_10);
ruby_version_v2_5_x!(ruby_2_5_0);
ruby_version_v2_5_x!(ruby_2_5_1);
ruby_version_v2_5_x!(ruby_2_5_2);
ruby_version_v2_5_x!(ruby_2_5_3);
ruby_version_v2_5_x!(ruby_2_5_4);
ruby_version_v2_5_x!(ruby_2_5_5);
ruby_version_v2_5_x!(ruby_2_5_6);
ruby_version_v2_5_x!(ruby_2_5_7);
ruby_version_v2_5_x!(ruby_2_5_8);
ruby_version_v2_5_x!(ruby_2_5_9);
ruby_version_v2_6_x!(ruby_2_6_0);
ruby_version_v2_6_x!(ruby_2_6_1);
ruby_version_v2_6_x!(ruby_2_6_2);
ruby_version_v2_6_x!(ruby_2_6_3);
ruby_version_v2_6_x!(ruby_2_6_4);
ruby_version_v2_6_x!(ruby_2_6_5);
ruby_version_v2_6_x!(ruby_2_6_6);
ruby_version_v2_6_x!(ruby_2_6_7);
ruby_version_v2_6_x!(ruby_2_6_8);
ruby_version_v2_6_x!(ruby_2_6_9);
ruby_version_v2_6_x!(ruby_2_6_10);
ruby_version_v2_7_x!(ruby_2_7_0);
ruby_version_v2_7_x!(ruby_2_7_1);
ruby_version_v2_7_x!(ruby_2_7_2);
ruby_version_v2_7_x!(ruby_2_7_3);
ruby_version_v2_7_x!(ruby_2_7_4);
ruby_version_v2_7_x!(ruby_2_7_5);
ruby_version_v2_7_x!(ruby_2_7_6);
ruby_version_v2_7_x!(ruby_2_7_7);
ruby_version_v2_7_x!(ruby_2_7_8);
ruby_version_v3_0_x!(ruby_3_0_0);
ruby_version_v3_0_x!(ruby_3_0_1);
ruby_version_v3_0_x!(ruby_3_0_2);
ruby_version_v3_0_x!(ruby_3_0_3);
ruby_version_v3_0_x!(ruby_3_0_4);
ruby_version_v3_0_x!(ruby_3_0_5);
ruby_version_v3_0_x!(ruby_3_0_6);
ruby_version_v3_0_x!(ruby_3_0_7);
ruby_version_v3_1_x!(ruby_3_1_0);
ruby_version_v3_1_x!(ruby_3_1_1);
ruby_version_v3_1_x!(ruby_3_1_2);
ruby_version_v3_1_x!(ruby_3_1_3);
ruby_version_v3_1_x!(ruby_3_1_4);
ruby_version_v3_1_x!(ruby_3_1_5);
ruby_version_v3_1_x!(ruby_3_1_6);
ruby_version_v3_1_x!(ruby_3_1_7);
ruby_version_v3_2_x!(ruby_3_2_0);
ruby_version_v3_2_x!(ruby_3_2_1);
ruby_version_v3_2_x!(ruby_3_2_2);
ruby_version_v3_2_x!(ruby_3_2_3);
ruby_version_v3_2_x!(ruby_3_2_4);
ruby_version_v3_2_x!(ruby_3_2_5);
ruby_version_v3_2_x!(ruby_3_2_6);
ruby_version_v3_2_x!(ruby_3_2_7);
ruby_version_v3_2_x!(ruby_3_2_8);
ruby_version_v3_2_x!(ruby_3_2_9);
ruby_version_v3_2_x!(ruby_3_2_10);
ruby_version_v3_2_x!(ruby_3_2_11);
ruby_version_v3_3_x!(ruby_3_3_0);
ruby_version_v3_3_x!(ruby_3_3_1);
ruby_version_v3_3_x!(ruby_3_3_2);
ruby_version_v3_3_x!(ruby_3_3_3);
ruby_version_v3_3_x!(ruby_3_3_4);
ruby_version_v3_3_x!(ruby_3_3_5);
ruby_version_v3_3_x!(ruby_3_3_6);
ruby_version_v3_3_x!(ruby_3_3_7);
ruby_version_v3_3_x!(ruby_3_3_8);
ruby_version_v3_3_x!(ruby_3_3_9);
ruby_version_v3_3_x!(ruby_3_3_10);
ruby_version_v3_3_x!(ruby_3_3_11);
ruby_version_v3_3_x!(ruby_3_3_12);
ruby_version_v3_3_x!(ruby_3_3_13);
ruby_version_v3_3_x!(ruby_3_3_14);
ruby_version_v3_3_x!(ruby_3_4_0);
ruby_version_v3_3_x!(ruby_3_4_1);
ruby_version_v3_3_x!(ruby_3_4_2);
ruby_version_v3_3_x!(ruby_3_4_3);
ruby_version_v3_3_x!(ruby_3_4_4);
ruby_version_v3_3_x!(ruby_3_4_5);
ruby_version_v3_3_x!(ruby_3_4_6);
ruby_version_v3_3_x!(ruby_3_4_7);
ruby_version_v3_3_x!(ruby_3_4_8);
ruby_version_v3_3_x!(ruby_3_4_9);
ruby_version_v3_3_x!(ruby_3_4_10);
ruby_version_v3_3_x!(ruby_3_4_11);
ruby_version_v3_3_x!(ruby_3_4_12);
ruby_version_v3_3_x!(ruby_3_4_13);
ruby_version_v4_0_x!(ruby_4_0_0);
ruby_version_v4_0_x!(ruby_4_0_1);
ruby_version_v4_0_x!(ruby_4_0_2);
ruby_version_v4_0_x!(ruby_4_0_3);
ruby_version_v4_0_x!(ruby_4_0_4);
ruby_version_v4_0_x!(ruby_4_0_5);
ruby_version_v4_0_x!(ruby_4_0_6);
ruby_version_v4_0_x!(ruby_4_0_7);
ruby_version_v4_0_x!(ruby_4_0_8);
ruby_version_v4_0_x!(ruby_4_0_9);
ruby_version_v4_0_x!(ruby_4_0_10);
ruby_version_v4_1_x!(ruby_4_1_0);

#[cfg(all(test, target_pointer_width = "64"))]
mod tests {
    use rbspy_testdata::*;
    use rstest::rstest;

    use crate::core::ruby_version;
    use crate::core::types::StackFrame;

    fn real_stack_trace_1_9_3() -> Vec<StackFrame> {
        vec![
            StackFrame::unknown_c_function(),
            StackFrame {
                name: "aaa".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(2),
            },
            StackFrame {
                name: "bbb".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(6),
            },
            StackFrame {
                name: "ccc".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(10),
            },
            StackFrame {
                name: "block in <main>".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(14),
            },
            StackFrame::unknown_c_function(),
            StackFrame {
                name: "<main>".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(13),
            },
        ]
    }

    fn real_stack_trace_2_7_2() -> Vec<StackFrame> {
        vec![
            StackFrame {
                name: "sleep [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "aaa".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some("/vagrant/ci/ruby-programs/infinite.rb".to_string()),
                lineno: Some(2),
            },
            StackFrame {
                name: "bbb".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some("/vagrant/ci/ruby-programs/infinite.rb".to_string()),
                lineno: Some(6),
            },
            StackFrame {
                name: "ccc".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some("/vagrant/ci/ruby-programs/infinite.rb".to_string()),
                lineno: Some(10),
            },
            StackFrame {
                name: "block in <main>".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some("/vagrant/ci/ruby-programs/infinite.rb".to_string()),
                lineno: Some(14),
            },
            StackFrame {
                name: "loop [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
        ]
    }

    fn real_stack_trace_3_1_0() -> Vec<StackFrame> {
        vec![
            StackFrame {
                name: "sleep [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "aaa".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/acj/workspace/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(2),
            },
            StackFrame {
                name: "bbb".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/acj/workspace/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(6),
            },
            StackFrame {
                name: "ccc".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/acj/workspace/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(10),
            },
            StackFrame {
                name: "block in <main>".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/acj/workspace/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(14),
            },
            StackFrame {
                name: "loop [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
        ]
    }

    fn real_stack_trace_3_2_0() -> Vec<StackFrame> {
        vec![
            StackFrame {
                name: "sleep [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "aaa".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/parallels/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(2),
            },
            StackFrame {
                name: "bbb".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/parallels/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(6),
            },
            StackFrame {
                name: "ccc".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/parallels/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(10),
            },
            StackFrame {
                name: "block in <main>".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/parallels/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(14),
            },
            StackFrame {
                name: "loop [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "<main>".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/parallels/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(13),
            },
        ]
    }

    fn real_stack_trace_3_3_0() -> Vec<StackFrame> {
        vec![
            StackFrame {
                name: "Kernel#sleep [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "Object#aaa".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                absolute_path: Some(
                    "/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                ),
                lineno: Some(8),
            },
            StackFrame {
                name: "Object#bbb".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                absolute_path: Some(
                    "/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                ),
                lineno: Some(12),
            },
            StackFrame {
                name: "Object#ccc".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                absolute_path: Some(
                    "/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                ),
                lineno: Some(16),
            },
            StackFrame {
                name: "block in <main>".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                absolute_path: Some(
                    "/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                ),
                lineno: Some(20),
            },
            StackFrame {
                name: "Kernel#loop".to_string(),
                relative_path: "<internal:kernel>".to_string(),
                absolute_path: None,
                lineno: Some(187),
            },
            StackFrame {
                name: "<main>".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                absolute_path: Some(
                    "/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                ),
                lineno: Some(19),
            },
        ]
    }

    fn real_stack_trace_with_classes_3_3_0() -> Vec<StackFrame> {
        vec![
            StackFrame {
                name: "Kernel#sleep [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "A#aaa".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu_with_classes.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu_with_classes.rb".to_string()),
                lineno: Some(9)
            },
            StackFrame {
                name: "B::Ab#bbb".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu_with_classes.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu_with_classes.rb".to_string()),
                lineno: Some(16)
            },
            StackFrame {
                name: "C::Cb#ccc".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu_with_classes.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu_with_classes.rb".to_string()),
                lineno: Some(24)
            },
            StackFrame {
                name: "block in looper".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu_with_classes.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu_with_classes.rb".to_string()),
                lineno: Some(31)
            },
            StackFrame {
                name: "Kernel#loop".to_string(),
                relative_path: "<internal:kernel>".to_string(),
                absolute_path: None,
                lineno: Some(187)
            },
            StackFrame {
                name: "Object#looper".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu_with_classes.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu_with_classes.rb".to_string()),
                lineno: Some(30)
            },
        ]
    }

    fn real_complex_trace_with_classes_3_3_0() -> Vec<StackFrame> {
        vec![
            StackFrame {
                name: "Kernel#sleep [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "block in hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(40),
            },
            StackFrame {
                name: "Kernel#loop".to_string(),
                relative_path: "<internal:kernel>".to_string(),
                absolute_path: None,
                lineno: Some(187),
            },
            StackFrame {
                name: "ClassA#hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(39),
            },
            StackFrame {
                name: "ModuleB::ClassB#hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(48),
            },
            StackFrame {
                name: "ModuleC.hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(55),
            },
            StackFrame {
                name: "ClassWithStaticMethod.hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(61),
            },
            StackFrame {
                name: "ModuleD#hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(67),
            },
            StackFrame {
                name: "#<ClassD:0x7f4c258bc770>.hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(84),
            },
            StackFrame {
                name: "ClassE#hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(89),
            },
            StackFrame {
                name: "UnboundMethod#bind_call [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "#<Refinement:0x7f4c258bbff0>#hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(104),
            },
            StackFrame {
                name: "ModuleE.hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(117),
            },
            StackFrame {
                name: "ClassH#method_missing".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(125),
            },
            StackFrame {
                name: "block in hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(132),
            },
            StackFrame {
                name: "Integer#times".to_string(),
                relative_path: "<internal:numeric>".to_string(),
                absolute_path: None,
                lineno: Some(237),
            },
            StackFrame {
                name: "ClassF#hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(131),
            },
            StackFrame {
                name: "#<Class:0x7f4c258bb190>.hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(146),
            },
            StackFrame {
                name: "#<Class:0x7f4c258bafb0>#hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(151),
            },
            StackFrame {
                name: "#<Module:0x7f4c258bad30>.hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(157),
            },
            StackFrame {
                name: "Object#method_with_complex_parameters".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(162),
            },
            StackFrame {
                name: "block (2 levels) in hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(173),
            },
            StackFrame {
                name: "ClassJ#hello_helper".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(167),
            },
            StackFrame {
                name: "block in hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(172),
            },
            StackFrame {
                name: "ClassJ#hello_helper".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(167),
            },
            StackFrame {
                name: "ClassJ#hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(171),
            },
            StackFrame {
                name: "hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: None,
                lineno: Some(181),
            },
            StackFrame {
                name: "Kernel#eval [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "ClassK#hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(181),
            },
            StackFrame {
                name: "hello".to_string(),
                relative_path: "(eval at /home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb:187)".to_string(),
                absolute_path: None,
                lineno: Some(1),
            },
            StackFrame {
                name: "BasicObject#instance_eval [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "ClassL#hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(187),
            },
            StackFrame {
                name: "hello".to_string(),
                relative_path: "(eval at /home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb:193)".to_string(),
                absolute_path: None,
                lineno: Some(1),
            },
            StackFrame {
                name: "Kernel#eval [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "ClassM#hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(193),
            },
            StackFrame {
                name: "Integer#times".to_string(),
                relative_path: "<internal:numeric>".to_string(),
                absolute_path: None,
                lineno: Some(237),
            },
            StackFrame {
                name: "#<#<Class:0x7f4c258b9bb0>:0x7f4c258b9bb0>.hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(208),
            },
            StackFrame {
                name: "Object#top_level_hello".to_string(),
                relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()),
                lineno: Some(212),
            },
            StackFrame {
                name: "InstanceMethod#work".to_string(),
                relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()),
                lineno: Some(5),
            },
            StackFrame {
                name: "ModuleMethod#call_instance".to_string(),
                relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()),
                lineno: Some(11),
            },
            StackFrame {
                name: "Object#work_main".to_string(),
                relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(),
                absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()),
                lineno: Some(21),
            },
            StackFrame {
                name: "Kernel#loop".to_string(),
                relative_path: "<internal:kernel>".to_string(),
                absolute_path: None,
                lineno: Some(187),
            },
        ]
    }

    fn real_complex_trace_with_classes_3_4_5() -> Vec<StackFrame> {
        vec![
            StackFrame { name: "Kernel#sleep [c function]".to_string(), relative_path: "(unknown)".to_string(), absolute_path: None, lineno: None },
            StackFrame { name: "block in hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(40) },
            StackFrame { name: "Kernel#loop".to_string(), relative_path: "<internal:kernel>".to_string(), absolute_path: None, lineno: Some(168) },
            StackFrame { name: "ClassA#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(39) },
            StackFrame { name: "ModuleB::ClassB#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(48) },
            StackFrame { name: "ModuleC.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(55) },
            StackFrame { name: "ClassWithStaticMethod.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(61) },
            StackFrame { name: "ModuleD#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(67) },
            StackFrame { name: "block in <top (required)>".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(75) },
            StackFrame { name: "block in <top (required)>".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(77) },
            StackFrame { name: "#<ClassD:0x7fbd4b0a24f8>.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(84) },
            StackFrame { name: "ClassE#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(89) },
            StackFrame { name: "UnboundMethod#bind_call [c function]".to_string(), relative_path: "(unknown)".to_string(), absolute_path: None, lineno: None },
            StackFrame { name: "#<Refinement:0x7fbd4b0a1e18>#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(104) },
            StackFrame { name: "ModuleE.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(117) },
            StackFrame { name: "ClassH#method_missing".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(125) },
            StackFrame { name: "block in hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(132) },
            StackFrame { name: "Integer#times".to_string(), relative_path: "<internal:numeric>".to_string(), absolute_path: None, lineno: Some(257) },
            StackFrame { name: "ClassF#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(131) },
            StackFrame { name: "block (2 levels) in <top (required)>".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(139) },
            StackFrame { name: "#<Class:0x7fbd4b0af6f8>.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(146) },
            StackFrame { name: "#<Class:0x7fbd4b0aeed8>#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(151) },
            StackFrame { name: "#<Module:0x7fbd4b0aed98>.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(157) },
            StackFrame { name: "Object#method_with_complex_parameters".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(162) },
            StackFrame { name: "block (2 levels) in hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(173) },
            StackFrame { name: "ClassJ#hello_helper".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(167) },
            StackFrame { name: "block in hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(172) },
            StackFrame { name: "ClassJ#hello_helper".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(167) },
            StackFrame { name: "ClassJ#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(171) },
            StackFrame { name: "<compiled>".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: None, lineno: Some(181) },
            StackFrame { name: "Kernel#eval [c function]".to_string(), relative_path: "(unknown)".to_string(), absolute_path: None, lineno: None },
            StackFrame { name: "ClassK#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(181) },
            StackFrame { name: "<compiled>".to_string(), relative_path: "(eval at /home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb:187)".to_string(), absolute_path: None, lineno: Some(1) },
            StackFrame { name: "BasicObject#instance_eval [c function]".to_string(), relative_path: "(unknown)".to_string(), absolute_path: None, lineno: None },
            StackFrame { name: "ClassL#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(187) },
            StackFrame { name: "<compiled>".to_string(), relative_path: "(eval at /home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb:193)".to_string(), absolute_path: None, lineno: Some(1) },
            StackFrame { name: "Kernel#eval [c function]".to_string(), relative_path: "(unknown)".to_string(), absolute_path: None, lineno: None },
            StackFrame { name: "ClassM#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(193) },
            StackFrame { name: "block (3 levels) in <top (required)>".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(200) },
            StackFrame { name: "Integer#times".to_string(), relative_path: "<internal:numeric>".to_string(), absolute_path: None, lineno: Some(257) },
            StackFrame { name: "block (2 levels) in <top (required)>".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(199) },
            StackFrame { name: "#<#<Class:0x7fbd4b0ae1b8>:0x7fbd4b0ae1b8>.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(208) },
            StackFrame { name: "Object#top_level_hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(212) },
            StackFrame { name: "InstanceMethod#work".to_string(), relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()), lineno: Some(5) },
            StackFrame { name: "ModuleMethod#call_instance".to_string(), relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()), lineno: Some(11) },
            StackFrame { name: "Object#work_main".to_string(), relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()), lineno: Some(21) },
            StackFrame { name: "block in <main>".to_string(), relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()), lineno: Some(25) },
            StackFrame { name: "Kernel#loop".to_string(), relative_path: "<internal:kernel>".to_string(), absolute_path: None, lineno: Some(168) },
            StackFrame { name: "<main>".to_string(), relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()), lineno: Some(24) },
        ]
    }

    fn real_stack_trace_4_0_0() -> Vec<StackFrame> {
        vec![
            StackFrame {
                name: "Kernel#sleep [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "Object#aaa".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                absolute_path: Some(
                    "/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                ),
                lineno: Some(8),
            },
            StackFrame {
                name: "Object#bbb".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                absolute_path: Some(
                    "/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                ),
                lineno: Some(12),
            },
            StackFrame {
                name: "Object#ccc".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                absolute_path: Some(
                    "/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                ),
                lineno: Some(16),
            },
            StackFrame {
                name: "Kernel#loop".to_string(),
                relative_path: "<internal:kernel>".to_string(),
                absolute_path: None,
                lineno: Some(169),
            },
        ]
    }

    fn real_stack_trace_4_1_0() -> Vec<StackFrame> {
        vec![
            StackFrame {
                name: "Kernel#sleep [c function]".to_string(),
                relative_path: "(unknown)".to_string(),
                absolute_path: None,
                lineno: None,
            },
            StackFrame {
                name: "Object#aaa".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                absolute_path: Some(
                    "/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                ),
                lineno: Some(8),
            },
            StackFrame {
                name: "Object#bbb".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                absolute_path: Some(
                    "/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                ),
                lineno: Some(12),
            },
            StackFrame {
                name: "Object#ccc".to_string(),
                relative_path: "ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                absolute_path: Some(
                    "/home/runner/work/rbspy/rbspy/ci/ruby-programs/infinite_on_cpu.rb".to_string(),
                ),
                lineno: Some(16),
            },
            StackFrame {
                name: "Kernel#loop".to_string(),
                relative_path: "<internal:kernel>".to_string(),
                absolute_path: None,
                lineno: Some(159),
            },
        ]
    }

    fn real_complex_trace_with_classes_4_1_0() -> Vec<StackFrame> {
        vec![
            StackFrame { name: "Kernel#sleep [c function]".to_string(), relative_path: "(unknown)".to_string(), absolute_path: None, lineno: None },
            StackFrame { name: "block in hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(40) },
            StackFrame { name: "Kernel#loop".to_string(), relative_path: "<internal:kernel>".to_string(), absolute_path: None, lineno: Some(159) },
            StackFrame { name: "ClassA#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(39) },
            StackFrame { name: "ModuleB::ClassB#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(48) },
            StackFrame { name: "ModuleC.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(55) },
            StackFrame { name: "ClassWithStaticMethod.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(61) },
            StackFrame { name: "ModuleD#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(67) },
            StackFrame { name: "block in <top (required)>".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(75) },
            StackFrame { name: "block in <top (required)>".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(77) },
            StackFrame { name: "#<ClassD:0x7fca33bba9e0>.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(84) },
            StackFrame { name: "ClassE#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(89) },
            StackFrame { name: "UnboundMethod#bind_call [c function]".to_string(), relative_path: "(unknown)".to_string(), absolute_path: None, lineno: None },
            StackFrame { name: "#<Refinement:0x7fca33bbb020>#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(104) },
            StackFrame { name: "ModuleE.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(117) },
            StackFrame { name: "ClassH#method_missing".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(125) },
            StackFrame { name: "block in hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(132) },
            StackFrame { name: "Integer#times".to_string(), relative_path: "<internal:numeric>".to_string(), absolute_path: None, lineno: Some(262) },
            StackFrame { name: "ClassF#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(131) },
            StackFrame { name: "block (2 levels) in <top (required)>".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(139) },
            StackFrame { name: "#<Class:0x7fca33bbb7a0>.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(146) },
            StackFrame { name: "#<Class:0x7fca33bbbc00>#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(151) },
            StackFrame { name: "#<Module:0x7fca33bbbd40>.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(157) },
            StackFrame { name: "Object#method_with_complex_parameters".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(162) },
            StackFrame { name: "block (2 levels) in hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(173) },
            StackFrame { name: "ClassJ#hello_helper".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(167) },
            StackFrame { name: "block in hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(172) },
            StackFrame { name: "ClassJ#hello_helper".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(167) },
            StackFrame { name: "ClassJ#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(171) },
            StackFrame { name: "<compiled>".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: None, lineno: Some(181) },
            StackFrame { name: "Kernel#eval [c function]".to_string(), relative_path: "(unknown)".to_string(), absolute_path: None, lineno: None },
            StackFrame { name: "ClassK#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(181) },
            StackFrame { name: "<compiled>".to_string(), relative_path: "(eval at /home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb:187)".to_string(), absolute_path: None, lineno: Some(1) },
            StackFrame { name: "BasicObject#instance_eval [c function]".to_string(), relative_path: "(unknown)".to_string(), absolute_path: None, lineno: None },
            StackFrame { name: "ClassL#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(187) },
            StackFrame { name: "<compiled>".to_string(), relative_path: "(eval at /home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb:193)".to_string(), absolute_path: None, lineno: Some(1) },
            StackFrame { name: "Kernel#eval [c function]".to_string(), relative_path: "(unknown)".to_string(), absolute_path: None, lineno: None },
            StackFrame { name: "ClassM#hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(193) },
            StackFrame { name: "block (3 levels) in <top (required)>".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(200) },
            StackFrame { name: "Integer#times".to_string(), relative_path: "<internal:numeric>".to_string(), absolute_path: None, lineno: Some(262) },
            StackFrame { name: "block (2 levels) in <top (required)>".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(199) },
            StackFrame { name: "#<#<Class:0x7fca33bbc4c0>:0x7fca33bbc4c0>.hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(208) },
            StackFrame { name: "Object#top_level_hello".to_string(), relative_path: "/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/interesting_backtrace_helper.rb".to_string()), lineno: Some(212) },
            StackFrame { name: "InstanceMethod#work".to_string(), relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()), lineno: Some(5) },
            StackFrame { name: "ModuleMethod#call_instance".to_string(), relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()), lineno: Some(11) },
            StackFrame { name: "Object#work_main".to_string(), relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()), lineno: Some(21) },
            StackFrame { name: "block in <main>".to_string(), relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()), lineno: Some(25) },
            StackFrame { name: "Kernel#loop".to_string(), relative_path: "<internal:kernel>".to_string(), absolute_path: None, lineno: Some(159) },
            StackFrame { name: "<main>".to_string(), relative_path: "ci/ruby-programs/cme_complex_labels.rb".to_string(), absolute_path: Some("/home/runner/work/rbspy/rbspy/ci/ruby-programs/cme_complex_labels.rb".to_string()), lineno: Some(24) },
        ]
    }

    fn real_stack_trace_main() -> Vec<StackFrame> {
        vec![
            StackFrame::unknown_c_function(),
            StackFrame {
                name: "aaa".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(2),
            },
            StackFrame {
                name: "bbb".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(6),
            },
            StackFrame {
                name: "ccc".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(10),
            },
            StackFrame {
                name: "block in <main>".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(14),
            },
            StackFrame::unknown_c_function(),
            StackFrame {
                name: "<main>".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(13),
            },
        ]
    }

    fn real_stack_trace() -> Vec<StackFrame> {
        vec![
            StackFrame::unknown_c_function(),
            StackFrame {
                name: "aaa".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(2),
            },
            StackFrame {
                name: "bbb".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(6),
            },
            StackFrame {
                name: "ccc".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(10),
            },
            StackFrame {
                name: "block in <main>".to_string(),
                relative_path: "ci/ruby-programs/infinite.rb".to_string(),
                absolute_path: Some(
                    "/home/bork/work/rbspy/ci/ruby-programs/infinite.rb".to_string(),
                ),
                lineno: Some(14),
            },
            StackFrame::unknown_c_function(),
        ]
    }

    // These tests on core dumps don't work on 32bit platforms (error is
    // "Not enough memory resources are available to complete this operation.")
    // disable.
    #[test]
    fn test_get_ruby_stack_trace_1_9_3() {
        let current_thread_addr = 0x823930;
        let stack_trace = ruby_version::ruby_1_9_3_0::get_stack_trace::<CoreDump>(
            current_thread_addr,
            0,
            None,
            &coredump_1_9_3(),
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_1_9_3(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_2_1_6() {
        let current_thread_addr = 0x562658abd7f0;
        let stack_trace = ruby_version::ruby_2_1_6::get_stack_trace::<CoreDump>(
            current_thread_addr,
            0,
            None,
            &coredump_2_1_6(),
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_main(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_2_1_6_2() {
        // this stack is from a ruby program that is just running `select`
        let current_thread_addr = 0x562efcd577f0;
        let stack_trace = ruby_version::ruby_2_1_6::get_stack_trace(
            current_thread_addr,
            0,
            None,
            &coredump_2_1_6_c_function(),
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(vec!(StackFrame::unknown_c_function()), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_2_4_0() {
        let current_thread_addr = 0x55df44959920;
        let stack_trace = ruby_version::ruby_2_4_0::get_stack_trace::<CoreDump>(
            current_thread_addr,
            0,
            None,
            &coredump_2_4_0(),
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_2_5_0() {
        let current_thread_addr = 0x55dd8c3b7758;
        let stack_trace = ruby_version::ruby_2_5_0::get_stack_trace::<CoreDump>(
            current_thread_addr,
            0,
            None,
            &coredump_2_5_0(),
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_2_7_2() {
        let current_thread_addr = 0x7fdd8d626070;
        let global_symbols_addr = Some(0x7fdd8d60eb80);
        let stack_trace = ruby_version::ruby_2_7_2::get_stack_trace::<CoreDump>(
            current_thread_addr,
            0,
            global_symbols_addr,
            &coredump_2_7_2(),
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_2_7_3() {
        let current_thread_addr = 0x7fdd8d626070;
        let global_symbols_addr = Some(0x7fdd8d60eb80);
        let stack_trace = ruby_version::ruby_2_7_3::get_stack_trace::<CoreDump>(
            current_thread_addr,
            0,
            global_symbols_addr,
            &coredump_2_7_2(),
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_2_7_4() {
        let current_thread_addr = 0x7fdd8d626070;
        let global_symbols_addr = Some(0x7fdd8d60eb80);
        let stack_trace = ruby_version::ruby_2_7_4::get_stack_trace::<CoreDump>(
            current_thread_addr,
            0,
            global_symbols_addr,
            &coredump_2_7_2(),
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_2_7_5() {
        let current_thread_addr = 0x7fdd8d626070;
        let global_symbols_addr = Some(0x7fdd8d60eb80);
        let stack_trace = ruby_version::ruby_2_7_5::get_stack_trace::<CoreDump>(
            current_thread_addr,
            0,
            global_symbols_addr,
            &coredump_2_7_2(),
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_2_7_6() {
        let current_thread_addr = 0x7fdd8d626070;
        let global_symbols_addr = Some(0x7fdd8d60eb80);
        let stack_trace = ruby_version::ruby_2_7_6::get_stack_trace::<CoreDump>(
            current_thread_addr,
            0,
            global_symbols_addr,
            &coredump_2_7_2(),
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_2_7_7() {
        let current_thread_addr = 0x7fdd8d626070;
        let global_symbols_addr = Some(0x7fdd8d60eb80);
        let stack_trace = ruby_version::ruby_2_7_7::get_stack_trace::<CoreDump>(
            current_thread_addr,
            0,
            global_symbols_addr,
            &coredump_2_7_2(),
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_2_7_8() {
        let current_thread_addr = 0x7fdd8d626070;
        let global_symbols_addr = Some(0x7fdd8d60eb80);
        let stack_trace = ruby_version::ruby_2_7_8::get_stack_trace::<CoreDump>(
            current_thread_addr,
            0,
            global_symbols_addr,
            &coredump_2_7_2(),
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_0_0() {
        let source = coredump_3_0_0();
        let vm_addr = 0x7fdacdab7470;
        let global_symbols_addr = Some(0x7fdacdaa9d80);
        let stack_trace = ruby_version::ruby_3_0_0::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_0_1() {
        let source = coredump_3_0_0();
        let vm_addr = 0x7fdacdab7470;
        let global_symbols_addr = Some(0x7fdacdaa9d80);
        let stack_trace = ruby_version::ruby_3_0_1::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_0_2() {
        let source = coredump_3_0_0();
        let vm_addr = 0x7fdacdab7470;
        let global_symbols_addr = Some(0x7fdacdaa9d80);
        let stack_trace = ruby_version::ruby_3_0_2::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_0_3() {
        let source = coredump_3_0_0();
        let vm_addr = 0x7fdacdab7470;
        let global_symbols_addr = Some(0x7fdacdaa9d80);
        let stack_trace = ruby_version::ruby_3_0_3::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_0_4() {
        let source = coredump_3_0_0();
        let vm_addr = 0x7fdacdab7470;
        let global_symbols_addr = Some(0x7fdacdaa9d80);
        let stack_trace = ruby_version::ruby_3_0_4::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_0_5() {
        let source = coredump_3_0_0();
        let vm_addr = 0x7fdacdab7470;
        let global_symbols_addr = Some(0x7fdacdaa9d80);
        let stack_trace = ruby_version::ruby_3_0_5::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_0_6() {
        let source = coredump_3_0_0();
        let vm_addr = 0x7fdacdab7470;
        let global_symbols_addr = Some(0x7fdacdaa9d80);
        let stack_trace = ruby_version::ruby_3_0_6::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_0_7() {
        let source = coredump_3_0_0();
        let vm_addr = 0x7fdacdab7470;
        let global_symbols_addr = Some(0x7fdacdaa9d80);
        let stack_trace = ruby_version::ruby_3_0_7::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_2_7_2(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_1_0() {
        let source = coredump_3_1_0();
        let vm_addr = 0x7f0dc0c83c58;
        let global_symbols_addr = Some(0x7f0dc0c75e80);
        let stack_trace = ruby_version::ruby_3_1_0::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_1_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_1_1() {
        let source = coredump_3_1_0();
        let vm_addr = 0x7f0dc0c83c58;
        let global_symbols_addr = Some(0x7f0dc0c75e80);
        let stack_trace = ruby_version::ruby_3_1_1::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_1_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_1_2() {
        let source = coredump_3_1_0();
        let vm_addr = 0x7f0dc0c83c58;
        let global_symbols_addr = Some(0x7f0dc0c75e80);
        let stack_trace = ruby_version::ruby_3_1_2::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_1_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_1_3() {
        let source = coredump_3_1_0();
        let vm_addr = 0x7f0dc0c83c58;
        let global_symbols_addr = Some(0x7f0dc0c75e80);
        let stack_trace = ruby_version::ruby_3_1_3::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_1_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_1_4() {
        let source = coredump_3_1_0();
        let vm_addr = 0x7f0dc0c83c58;
        let global_symbols_addr = Some(0x7f0dc0c75e80);
        let stack_trace = ruby_version::ruby_3_1_4::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_1_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_1_5() {
        let source = coredump_3_1_0();
        let vm_addr = 0x7f0dc0c83c58;
        let global_symbols_addr = Some(0x7f0dc0c75e80);
        let stack_trace = ruby_version::ruby_3_1_5::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_1_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_1_6() {
        let source = coredump_3_1_0();
        let vm_addr = 0x7f0dc0c83c58;
        let global_symbols_addr = Some(0x7f0dc0c75e80);
        let stack_trace = ruby_version::ruby_3_1_6::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_1_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_1_7() {
        let source = coredump_3_1_0();
        let vm_addr = 0x7f0dc0c83c58;
        let global_symbols_addr = Some(0x7f0dc0c75e80);
        let stack_trace = ruby_version::ruby_3_1_7::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_1_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_2_0() {
        let source = coredump_3_2_0();
        let vm_addr = 0xffffb8034578;
        let global_symbols_addr = Some(0xffffb8025340);
        let stack_trace = ruby_version::ruby_3_2_0::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_2_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_2_1() {
        let source = coredump_3_2_0();
        let vm_addr = 0xffffb8034578;
        let global_symbols_addr = Some(0xffffb8025340);
        let stack_trace = ruby_version::ruby_3_2_1::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_2_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_2_2() {
        let source = coredump_3_2_0();
        let vm_addr = 0xffffb8034578;
        let global_symbols_addr = Some(0xffffb8025340);
        let stack_trace = ruby_version::ruby_3_2_2::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_2_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_2_3() {
        let source = coredump_3_2_0();
        let vm_addr = 0xffffb8034578;
        let global_symbols_addr = Some(0xffffb8025340);
        let stack_trace = ruby_version::ruby_3_2_3::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_2_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_2_4() {
        let source = coredump_3_2_0();
        let vm_addr = 0xffffb8034578;
        let global_symbols_addr = Some(0xffffb8025340);
        let stack_trace = ruby_version::ruby_3_2_4::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_2_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_2_5() {
        let source = coredump_3_2_0();
        let vm_addr = 0xffffb8034578;
        let global_symbols_addr = Some(0xffffb8025340);
        let stack_trace = ruby_version::ruby_3_2_5::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_2_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_2_6() {
        let source = coredump_3_2_0();
        let vm_addr = 0xffffb8034578;
        let global_symbols_addr = Some(0xffffb8025340);
        let stack_trace = ruby_version::ruby_3_2_6::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_2_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_2_7() {
        let source = coredump_3_2_0();
        let vm_addr = 0xffffb8034578;
        let global_symbols_addr = Some(0xffffb8025340);
        let stack_trace = ruby_version::ruby_3_2_7::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_2_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_2_8() {
        let source = coredump_3_2_0();
        let vm_addr = 0xffffb8034578;
        let global_symbols_addr = Some(0xffffb8025340);
        let stack_trace = ruby_version::ruby_3_2_8::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_2_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_2_9() {
        let source = coredump_3_2_0();
        let vm_addr = 0xffffb8034578;
        let global_symbols_addr = Some(0xffffb8025340);
        let stack_trace = ruby_version::ruby_3_2_9::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_2_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_2_10() {
        let source = coredump_3_2_0();
        let vm_addr = 0xffffb8034578;
        let global_symbols_addr = Some(0xffffb8025340);
        let stack_trace = ruby_version::ruby_3_2_10::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_2_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_2_11() {
        let source = coredump_3_2_0();
        let vm_addr = 0xffffb8034578;
        let global_symbols_addr = Some(0xffffb8025340);
        let stack_trace = ruby_version::ruby_3_2_11::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_2_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_0() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_0::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_with_classes_3_3_0() {
        let source = coredump_with_classes_3_3_0();
        let vm_addr = 0x7f58cb7f4988;
        let global_symbols_addr = Some(0x7f58cb7e3c60);
        let stack_trace = ruby_version::ruby_3_3_0::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(
            real_stack_trace_with_classes_3_3_0(),
            stack_trace.unwrap().trace
        );
    }

    #[test]
    fn test_get_ruby_stack_trace_cache_consistency_3_3_0() {
        let source = coredump_with_classes_3_3_0();
        let vm_addr = 0x7f58cb7f4988;
        let global_symbols_addr = Some(0x7f58cb7e3c60);
        let mut cache = crate::core::types::StackScannerCache::default();
        let mut sample = || {
            ruby_version::ruby_3_3_0::get_stack_trace::<CoreDump>(
                0,
                vm_addr,
                global_symbols_addr,
                &source,
                0,
                false,
                &mut cache,
            )
            .unwrap()
            .unwrap()
            .trace
        };
        let first = sample();
        let second = sample();
        assert_eq!(real_stack_trace_with_classes_3_3_0(), first);
        assert_eq!(first, second);
    }

    struct FakeMemory {
        base: usize,
        bytes: Vec<u8>,
    }

    impl FakeMemory {
        fn new(base: usize, len: usize) -> Self {
            FakeMemory {
                base,
                bytes: vec![0; len],
            }
        }

        fn write_word(&mut self, addr: usize, value: usize) {
            let start = addr - self.base;
            self.bytes[start..start + std::mem::size_of::<usize>()]
                .copy_from_slice(&value.to_ne_bytes());
        }

        fn write_u32(&mut self, addr: usize, value: u32) {
            let start = addr - self.base;
            self.bytes[start..start + std::mem::size_of::<u32>()]
                .copy_from_slice(&value.to_ne_bytes());
        }
    }

    impl crate::core::process::ProcessMemory for FakeMemory {
        fn read(&self, addr: usize, buf: &mut [u8]) -> Result<(), remoteprocess::Error> {
            let out_of_range =
                || remoteprocess::Error::Other(format!("unmapped read at {addr:#x}"));
            let start = addr.checked_sub(self.base).ok_or_else(out_of_range)?;
            let end = start.checked_add(buf.len()).ok_or_else(out_of_range)?;
            if end > self.bytes.len() {
                return Err(out_of_range());
            }
            buf.copy_from_slice(&self.bytes[start..end]);
            Ok(())
        }
    }

    #[rstest]
    #[case::without_vm_clock(0)] // Non-Windows platforms
    #[case::with_vm_clock(std::mem::size_of::<usize>())] // Windows
    fn test_execution_context_with_shifted_thread_ptr(#[case] thread_ptr_shift: usize) {
        use bindings::ruby_3_3_0::{rb_execution_context_struct, rb_thread_struct};

        const BASE: usize = 0x1000_0000;
        let word = std::mem::size_of::<usize>();

        let vm_ptr_slot = BASE;
        let vm_addr = BASE + 0x1000;
        let ractor_addr = BASE + 0x3000;
        let thread_addr = BASE + 0x5000;
        let ec_addr = BASE + 0x7000;
        let stack_start = BASE + 0x9000;
        let stack_words = 64;
        let cfp = stack_start + 16 * word;

        let mut memory = FakeMemory::new(BASE, 0xC000);
        memory.write_word(vm_ptr_slot, vm_addr);

        // The main thread pointer lives a few words into rb_vm_struct, and running_ec is in the
        // middle of rb_ractor_struct. get_execution_context should be able to find the EC and
        // thread pointer wherever they are.
        memory.write_word(vm_addr + 7 * word, thread_addr);
        memory.write_word(ractor_addr + 54 * word, ec_addr);

        memory.write_word(
            thread_addr + std::mem::offset_of!(rb_thread_struct, ractor),
            ractor_addr,
        );
        memory.write_word(
            thread_addr + std::mem::offset_of!(rb_thread_struct, vm),
            vm_addr,
        );
        memory.write_word(
            thread_addr + std::mem::offset_of!(rb_thread_struct, ec),
            ec_addr,
        );

        memory.write_word(
            ec_addr + std::mem::offset_of!(rb_execution_context_struct, vm_stack),
            stack_start,
        );
        memory.write_word(
            ec_addr + std::mem::offset_of!(rb_execution_context_struct, vm_stack_size),
            stack_words,
        );
        memory.write_word(
            ec_addr + std::mem::offset_of!(rb_execution_context_struct, cfp),
            cfp,
        );
        memory.write_word(
            ec_addr
                + std::mem::offset_of!(rb_execution_context_struct, thread_ptr)
                + thread_ptr_shift,
            thread_addr,
        );

        let mut cache = crate::core::types::StackScannerCache::default();
        for _ in 0..2 {
            let found = ruby_version::ruby_3_3_0::get_execution_context(
                0,
                vm_ptr_slot,
                &memory,
                &mut cache,
            )
            .unwrap();
            assert_eq!(ec_addr, found);
        }
    }

    /// Lays out a minimal Ruby 4.0 VM whose main thread's cfp is `cfp_offset` bytes past the
    /// stack base, which is the slot of the dummy frame pushed by rb_ec_initialize_vm_stack
    fn fake_vm_4_0_0(cfp_offset: isize) -> (FakeMemory, usize) {
        use bindings::ruby_4_0_0::{
            rb_control_frame_t, rb_execution_context_struct, rb_thread_struct, VALUE,
        };

        const BASE: usize = 0x1000_0000;
        let word = std::mem::size_of::<usize>();

        let vm_ptr_slot = BASE;
        let vm_addr = BASE + 0x1000;
        let ractor_addr = BASE + 0x3000;
        let thread_addr = BASE + 0x5000;
        let ec_addr = BASE + 0x7000;
        let stack_start = BASE + 0x9000;
        let stack_words = 64;
        let stack_base = stack_start + stack_words * std::mem::size_of::<VALUE>()
            - std::mem::size_of::<rb_control_frame_t>();
        let cfp = stack_base.checked_add_signed(cfp_offset).unwrap();

        let mut memory = FakeMemory::new(BASE, 0xC000);
        memory.write_word(vm_ptr_slot, vm_addr);
        memory.write_word(vm_addr + 7 * word, thread_addr);
        memory.write_word(ractor_addr + 54 * word, ec_addr);
        for (offset, value) in [
            (std::mem::offset_of!(rb_thread_struct, ractor), ractor_addr),
            (std::mem::offset_of!(rb_thread_struct, vm), vm_addr),
            (std::mem::offset_of!(rb_thread_struct, ec), ec_addr),
        ] {
            memory.write_word(thread_addr + offset, value);
        }
        for (offset, value) in [
            (
                std::mem::offset_of!(rb_execution_context_struct, vm_stack),
                stack_start,
            ),
            (
                std::mem::offset_of!(rb_execution_context_struct, vm_stack_size),
                stack_words,
            ),
            (std::mem::offset_of!(rb_execution_context_struct, cfp), cfp),
            (
                std::mem::offset_of!(rb_execution_context_struct, thread_ptr),
                thread_addr,
            ),
        ] {
            memory.write_word(ec_addr + offset, value);
        }
        (memory, vm_ptr_slot)
    }

    #[test]
    fn test_get_stack_trace_with_only_dummy_frame_4_0_0() {
        // Between thread init and the first Ruby frame push (e.g. when the interpreter is
        // booting up), cfp sits at the stack base and there are no Ruby frames to report
        let (memory, vm_ptr_slot) = fake_vm_4_0_0(0);
        let trace = ruby_version::ruby_4_0_0::get_stack_trace(
            0,
            vm_ptr_slot,
            None,
            &memory,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(vec![StackFrame::unknown_c_function()], trace.trace);
    }

    #[test]
    fn test_get_stack_trace_with_cfp_past_stack_base_4_0_0() {
        let (memory, vm_ptr_slot) = fake_vm_4_0_0(std::mem::size_of::<usize>() as isize);
        let err = ruby_version::ruby_4_0_0::get_stack_trace(
            0,
            vm_ptr_slot,
            None,
            &memory,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap_err();
        assert!(
            format!("{err:#}").contains("out of sync"),
            "unexpected error: {err:#}"
        );
    }

    // The line table of `work` from https://github.com/rbspy/rbspy/issues/409
    const WORK_LINE_TABLE: [(u32, u32); 10] = [
        (0, 2),
        (3, 3),
        (9, 4),
        (16, 3),
        (26, 6),
        (29, 7),
        (35, 8),
        (42, 7),
        (52, 10),
        (58, 11),
    ];

    /// Writes (position, line_no) entries at `base` in the layout of `$entry`, which is
    /// iseq_line_info_entry or iseq_insn_info_entry before ruby 2.6
    macro_rules! write_position_line_table(
        ($entry:ty, $memory:expr, $base:expr, $entries:expr) => (
            for (i, (position, line_no)) in $entries.iter().enumerate() {
                let entry = $base + i * std::mem::size_of::<$entry>();
                $memory.write_u32(entry + std::mem::offset_of!($entry, position), *position);
                $memory.write_u32(entry + std::mem::offset_of!($entry, line_no), *line_no);
            }
        )
    );

    #[rstest]
    #[case::first_loop_body(14, 4)]
    #[case::first_loop_condition(22, 3)]
    #[case::second_loop_body(40, 8)]
    #[case::sum(56, 10)]
    #[case::pc_at_end(59, 11)]
    fn test_get_lineno_2_5_0(#[case] pc_words: usize, #[case] expected: usize) {
        use bindings::ruby_2_5_0::{
            iseq_insn_info_entry, rb_control_frame_t, rb_iseq_constant_body,
        };
        const BASE: usize = 0x1000_0000;
        let mut memory = FakeMemory::new(BASE, 0x1000);
        write_position_line_table!(iseq_insn_info_entry, memory, BASE, WORK_LINE_TABLE);

        let mut iseq: rb_iseq_constant_body = unsafe { std::mem::zeroed() };
        iseq.iseq_encoded = 0x2000_0000 as *const _;
        iseq.iseq_size = 59;
        iseq.insns_info = BASE as *const _;
        iseq.insns_info_size = WORK_LINE_TABLE.len() as u32;
        let mut cfp: rb_control_frame_t = unsafe { std::mem::zeroed() };
        cfp.pc = (iseq.iseq_encoded as usize + pc_words * std::mem::size_of::<usize>()) as *const _;

        let lineno = ruby_version::ruby_2_5_0::get_lineno(&iseq, &cfp, &memory).unwrap();
        assert_eq!(lineno, expected);
    }

    #[rstest]
    #[case::first_loop_body(14, 4)]
    #[case::first_loop_condition(22, 3)]
    #[case::second_loop_body(40, 8)]
    #[case::sum(56, 10)]
    #[case::pc_at_end(59, 11)]
    fn test_get_lineno_2_4_0(#[case] pc_words: usize, #[case] expected: usize) {
        use bindings::ruby_2_4_0::{
            iseq_line_info_entry, rb_control_frame_t, rb_iseq_constant_body,
        };
        const BASE: usize = 0x1000_0000;
        let mut memory = FakeMemory::new(BASE, 0x1000);
        write_position_line_table!(iseq_line_info_entry, memory, BASE, WORK_LINE_TABLE);

        let mut iseq: rb_iseq_constant_body = unsafe { std::mem::zeroed() };
        iseq.iseq_encoded = 0x2000_0000 as *const _;
        iseq.iseq_size = 59;
        iseq.line_info_table = BASE as *const _;
        iseq.line_info_size = WORK_LINE_TABLE.len() as u32;
        let mut cfp: rb_control_frame_t = unsafe { std::mem::zeroed() };
        cfp.pc = (iseq.iseq_encoded as usize + pc_words * std::mem::size_of::<usize>()) as *const _;

        let lineno = ruby_version::ruby_2_4_0::get_lineno(&iseq, &cfp, &memory).unwrap();
        assert_eq!(lineno, expected);
    }

    #[test]
    fn test_get_lineno_with_pc_before_first_entry_2_5_0() {
        use bindings::ruby_2_5_0::{
            iseq_insn_info_entry, rb_control_frame_t, rb_iseq_constant_body,
        };
        const BASE: usize = 0x1000_0000;
        let entry_size = std::mem::size_of::<iseq_insn_info_entry>();

        // A pc of iseq_encoded gives pos 0, which comes before the first entry's position.
        let mut memory = FakeMemory::new(BASE, 0x1000);
        for (i, (position, line_no)) in [(10, 7), (20, 8)].into_iter().enumerate() {
            let entry = BASE + i * entry_size;
            memory.write_u32(
                entry + std::mem::offset_of!(iseq_insn_info_entry, position),
                position,
            );
            memory.write_u32(
                entry + std::mem::offset_of!(iseq_insn_info_entry, line_no),
                line_no,
            );
        }

        let mut iseq: rb_iseq_constant_body = unsafe { std::mem::zeroed() };
        iseq.iseq_encoded = 0x2000_0000 as *const _;
        iseq.insns_info = BASE as *const _;
        iseq.insns_info_size = 2;
        let mut cfp: rb_control_frame_t = unsafe { std::mem::zeroed() };
        cfp.pc = iseq.iseq_encoded;

        let lineno = ruby_version::ruby_2_5_0::get_lineno(&iseq, &cfp, &memory).unwrap();
        assert_eq!(lineno, 7);
    }

    /// Port of succ_index_table_create from iseq.c, for building tables to read back.
    /// https://github.com/ruby/ruby/blob/v3_4_0/iseq.c#L4211
    fn build_succ_index_table(max_pos: usize, positions: &[usize]) -> Vec<u8> {
        use ruby_version::succ_index_table::{
            SuccDictBlock, SuccIndexTable, IMMEDIATE_TABLE_SIZE, IMM_PART_LEN,
        };
        let imm_size = if max_pos < IMMEDIATE_TABLE_SIZE {
            max_pos.div_ceil(9)
        } else {
            IMM_PART_LEN
        };
        let succ_size = if max_pos < IMMEDIATE_TABLE_SIZE {
            0
        } else {
            (max_pos - IMMEDIATE_TABLE_SIZE).div_ceil(512)
        };
        let mut imm_part = [0u64; IMM_PART_LEN];
        let mut blocks = vec![];
        let mut r = 0;
        for (j, imm) in imm_part.iter_mut().enumerate().take(imm_size) {
            for i in 0..9 {
                if r < positions.len() && positions[r] == j * 9 + i {
                    r += 1;
                }
                *imm |= (r as u64) << (7 * i);
            }
        }
        for k in 0..succ_size {
            let mut block = SuccDictBlock {
                rank: r as u32,
                small_block_ranks: 0,
                bits: [0; 8],
            };
            let mut small_rank = 0u64;
            for j in 0..8 {
                if j > 0 {
                    block.small_block_ranks |= small_rank << (9 * (j - 1));
                }
                for i in 0..64 {
                    if r < positions.len()
                        && positions[r] == k * 512 + j * 64 + i + IMMEDIATE_TABLE_SIZE
                    {
                        block.bits[j] |= 1 << i;
                        r += 1;
                    }
                }
                small_rank += block.bits[j].count_ones() as u64;
            }
            blocks.push(block);
        }
        assert_eq!(r, positions.len(), "positions must be sorted and < max_pos");

        let block_size = std::mem::size_of::<SuccDictBlock>();
        let succ_offset = std::mem::offset_of!(SuccIndexTable, succ_part);
        let mut bytes = vec![0u8; succ_offset + blocks.len() * block_size];
        for (i, word) in imm_part.iter().enumerate() {
            bytes[i * 8..i * 8 + 8].copy_from_slice(&word.to_ne_bytes());
        }
        for (k, block) in blocks.iter().enumerate() {
            let start = succ_offset + k * block_size;
            let raw = unsafe {
                std::slice::from_raw_parts(block as *const SuccDictBlock as *const u8, block_size)
            };
            bytes[start..start + block_size].copy_from_slice(raw);
        }
        bytes
    }

    #[rstest]
    #[case::immediate_only(40, vec![0, 3, 9, 16, 26, 29, 35])]
    #[case::boundary(60, vec![0, 8, 9, 53, 54, 55, 59])]
    #[case::many_blocks(1800, (0..1800).filter(|p| p % 7 == 0 || p % 64 == 63 || (565..640).contains(p)).collect())]
    fn test_succ_index_lookup(#[case] max_pos: usize, #[case] positions: Vec<usize>) {
        const BASE: usize = 0x1000_0000;
        let bytes = build_succ_index_table(max_pos, &positions);
        let mut memory = FakeMemory::new(BASE, bytes.len());
        memory.bytes.copy_from_slice(&bytes);

        for pos in 0..max_pos {
            let expected = positions.iter().filter(|&&p| p <= pos).count();
            let rank = ruby_version::succ_index_table::lookup(BASE, pos, &memory).unwrap();
            assert_eq!(rank, expected, "pos {pos}");
        }
    }

    fn fake_iseq_3_4_10(
        iseq_size: usize,
        entries: &[(usize, u32)],
    ) -> (bindings::ruby_3_4_10::rb_iseq_constant_body, FakeMemory) {
        use bindings::ruby_3_4_10::{iseq_insn_info_entry, rb_iseq_constant_body};
        const BASE: usize = 0x1000_0000;
        const TABLE: usize = BASE + 0x1000;
        let entry_size = std::mem::size_of::<iseq_insn_info_entry>();

        let positions: Vec<usize> = entries.iter().map(|e| e.0).collect();
        let table = build_succ_index_table(iseq_size, &positions);
        let mut memory = FakeMemory::new(BASE, 0x1000 + table.len());
        memory.bytes[0x1000..].copy_from_slice(&table);
        for (i, (_, line_no)) in entries.iter().enumerate() {
            memory.write_u32(
                BASE + i * entry_size + std::mem::offset_of!(iseq_insn_info_entry, line_no),
                *line_no,
            );
        }

        let mut iseq: rb_iseq_constant_body = unsafe { std::mem::zeroed() };
        iseq.iseq_encoded = 0x2000_0000 as *mut _;
        iseq.iseq_size = iseq_size as u32;
        iseq.insns_info.body = BASE as *mut _;
        iseq.insns_info.size = entries.len() as u32;
        iseq.insns_info.succ_index_table = TABLE as *mut _;
        (iseq, memory)
    }

    #[rstest]
    #[case::pc_at_start(0, 2)]
    #[case::first_loop_body(14, 4)]
    #[case::first_loop_condition(22, 3)]
    #[case::second_loop_body(40, 8)]
    #[case::second_loop_condition(48, 7)]
    #[case::sum(56, 10)]
    #[case::pc_at_end(59, 11)]
    fn test_get_lineno_3_4_10(#[case] pc_words: usize, #[case] expected: usize) {
        use bindings::ruby_3_4_10::rb_control_frame_t;
        let entries = WORK_LINE_TABLE.map(|(position, line)| (position as usize, line));
        let (iseq, memory) = fake_iseq_3_4_10(59, &entries);
        let mut cfp: rb_control_frame_t = unsafe { std::mem::zeroed() };
        cfp.pc = (iseq.iseq_encoded as usize + pc_words * std::mem::size_of::<usize>()) as *const _;

        let lineno = ruby_version::ruby_3_4_10::get_lineno(&iseq, &cfp, &memory).unwrap();
        assert_eq!(lineno, expected);
    }

    #[rstest]
    #[case::pc_before_iseq(-8)]
    #[case::pc_misaligned(5)]
    #[case::pc_past_end(60 * 8)]
    fn test_get_lineno_with_bad_pc_3_4_10(#[case] pc_offset: isize) {
        use bindings::ruby_3_4_10::rb_control_frame_t;
        let (iseq, memory) = fake_iseq_3_4_10(59, &[(0, 2), (58, 11)]);
        let mut cfp: rb_control_frame_t = unsafe { std::mem::zeroed() };
        cfp.pc = (iseq.iseq_encoded as isize + pc_offset) as *const _;

        assert!(ruby_version::ruby_3_4_10::get_lineno(&iseq, &cfp, &memory).is_err());
    }

    #[test]
    fn test_rb_class_real_with_cyclic_super_chain_3_3_0() {
        use bindings::ruby_3_3_0::RClass;
        const BASE: usize = 0x1000_0000;
        const RUBY_T_ICLASS: usize = 0x1c;

        // Two iclasses that are each other's superclass (A -> B -> A).
        let class_a = BASE;
        let class_b = BASE + 0x100;

        let mut memory = FakeMemory::new(BASE, 0x1000);
        for (klass, super_) in [(class_a, class_b), (class_b, class_a)] {
            memory.write_word(klass, RUBY_T_ICLASS); // basic.flags
            memory.write_word(klass + std::mem::offset_of!(RClass, super_), super_);
        }

        let result = ruby_version::ruby_3_3_0::rb_class_real(class_a, &memory);
        assert!(result.is_err());
    }

    #[test]
    fn test_rb_class_real_with_cyclic_super_chain_4_0_7() {
        use bindings::ruby_4_0_7::{rb_classext_struct, RClass_and_rb_classext_t};
        const BASE: usize = 0x1000_0000;
        const RUBY_T_ICLASS: usize = 0x1c;

        // Two iclasses that are each other's superclass (A -> B -> A).
        let class_a = BASE;
        let class_b = BASE + 0x200;
        let super_offset = std::mem::offset_of!(RClass_and_rb_classext_t, classext)
            + std::mem::offset_of!(rb_classext_struct, super_);

        let mut memory = FakeMemory::new(BASE, 0x1000);
        for (klass, super_) in [(class_a, class_b), (class_b, class_a)] {
            memory.write_word(klass, RUBY_T_ICLASS); // basic.flags
            memory.write_word(klass + super_offset, super_);
        }

        let result = ruby_version::ruby_4_0_7::rb_class_real(class_a, &memory);
        assert!(result.is_err());
    }

    const JIT_ENTRY_SIZE_4_1_0: usize = std::mem::size_of::<bindings::ruby_4_1_0::rb_jit_func_t>();

    /// Writes an iseq body the way a ruby built with or without a JIT would
    fn write_iseq_body_4_1_0(
        memory: &mut FakeMemory,
        addr: usize,
        body: &bindings::ruby_4_1_0::rb_iseq_constant_body,
        has_jit_entry: bool,
    ) {
        let bytes = unsafe {
            std::slice::from_raw_parts(body as *const _ as *const u8, std::mem::size_of_val(body))
        };
        let bytes = &bytes[if has_jit_entry {
            0
        } else {
            JIT_ENTRY_SIZE_4_1_0
        }..];
        let start = addr - memory.base;
        memory.bytes[start..start + bytes.len()].copy_from_slice(bytes);
    }

    #[rstest]
    #[case::with_jit_entry(true)]
    #[case::without_jit_entry(false)]
    fn test_copy_iseq_body_4_1_0(#[case] has_jit_entry: bool) {
        use bindings::ruby_4_1_0::{rb_iseq_constant_body, rb_iseq_struct};
        use ruby_version::ruby_4_1_0::{copy_iseq_body, copy_local_iseq_body};
        const BASE: usize = 0x1000_0000;
        let word = std::mem::size_of::<usize>();
        let (block_addr, method_iseq, method_addr) = (BASE, BASE + 0x200, BASE + 0x300);
        let encoded = BASE + 0x800;

        let mut memory = FakeMemory::new(BASE, 0x1000);
        let mut block: rb_iseq_constant_body = unsafe { std::mem::zeroed() };
        block.iseq_encoded = encoded as *mut _;
        block.stack_max = 5;
        block.local_table_size = 2;
        block.location.label = 0x1234;
        block.set_has_parent(true);
        write_iseq_body_4_1_0(&mut memory, block_addr, &block, has_jit_entry);
        let link = block_addr + std::mem::size_of_val(&block)
            - if has_jit_entry {
                0
            } else {
                JIT_ENTRY_SIZE_4_1_0
            };
        memory.write_word(link + word, method_iseq);
        memory.write_word(
            method_iseq + std::mem::offset_of!(rb_iseq_struct, body),
            method_addr,
        );
        let mut method: rb_iseq_constant_body = unsafe { std::mem::zeroed() };
        method.iseq_encoded = (BASE + 0x900) as *mut _;
        method.location.label = 0x5678;
        write_iseq_body_4_1_0(&mut memory, method_addr, &method, has_jit_entry);

        let (body, layout) = copy_iseq_body(block_addr, encoded + 3 * word, &memory).unwrap();
        assert_eq!(body.iseq_encoded as usize, encoded);
        assert_eq!(body.location.label as usize, 0x1234);
        let local = copy_local_iseq_body(block_addr, &body, layout, &memory)
            .unwrap()
            .unwrap();
        assert_eq!(local.location.label as usize, 0x5678);

        assert!(copy_iseq_body(block_addr, encoded - word, &memory).is_err());
    }

    #[rstest]
    #[case::with_jit_entry(true)]
    #[case::without_jit_entry(false)]
    fn test_copy_iseq_body_with_stale_pc_4_1_0(#[case] has_jit_entry: bool) {
        use bindings::ruby_4_1_0::rb_iseq_constant_body;
        use ruby_version::ruby_4_1_0::copy_iseq_body;
        const BASE: usize = 0x1000_0000;
        const T_STRING: usize = 0x5;
        let (addr, encoded, label, pathobj) = (BASE, BASE + 0x800, BASE + 0x900, BASE + 0xa00);

        let mut memory = FakeMemory::new(BASE, 0x1000);
        memory.write_word(label, T_STRING);
        // The path is next to the label, and can also be a string
        memory.write_word(pathobj, T_STRING);
        let mut body: rb_iseq_constant_body = unsafe { std::mem::zeroed() };
        body.iseq_encoded = encoded as *mut _;
        body.location.label = label as _;
        body.location.pathobj = pathobj as _;
        body.location.first_lineno = 20;
        body.location.node_id = 3;
        write_iseq_body_4_1_0(&mut memory, addr, &body, has_jit_entry);

        for stale_pc in [0, BASE - 0x1000] {
            let (copied, _) = copy_iseq_body(addr, stale_pc, &memory).unwrap();
            assert_eq!(copied.iseq_encoded as usize, encoded);
            assert_eq!(copied.location.label as usize, label);
        }
    }

    #[test]
    fn test_copy_iseq_body_at_end_of_mapping_4_1_0() {
        use bindings::ruby_4_1_0::rb_iseq_constant_body;
        use ruby_version::ruby_4_1_0::copy_iseq_body;
        const BASE: usize = 0x1000_0000;
        const LEN: usize = 0x1000;

        // Without jit_entry, the body is shorter than our binding. Reading the binding's full size
        // would run past the end of the mapping.
        let mut body: rb_iseq_constant_body = unsafe { std::mem::zeroed() };
        let addr = BASE + LEN - (std::mem::size_of_val(&body) - JIT_ENTRY_SIZE_4_1_0);
        body.iseq_encoded = BASE as *mut _;
        body.source_hash = 0x5678;
        let mut memory = FakeMemory::new(BASE, LEN);
        write_iseq_body_4_1_0(&mut memory, addr, &body, false);

        let (copied, _) = copy_iseq_body(addr, BASE + 8, &memory).unwrap();
        assert_eq!(copied.iseq_encoded as usize, BASE);
        assert_eq!(copied.source_hash, 0x5678);

        // A body that can't be read with either layout is still an error
        assert!(copy_iseq_body(BASE + LEN, BASE + 8, &memory).is_err());
    }

    #[rstest]
    #[case::not_started(0, false, Some(10))]
    #[case::after_first_insn(2, false, Some(11))]
    #[case::line_before_first_lineno(3, false, Some(9))]
    #[case::pc_at_end(5, false, Some(14))]
    #[case::pc_past_end(6, false, None)]
    #[case::overflowed_sizes(5, true, Some(14))]
    fn test_get_lineno_packed_4_1_0(
        #[case] pc_words: usize,
        #[case] sizes_overflowed: bool,
        #[case] expected: Option<usize>,
    ) {
        use bindings::ruby_4_1_0::{rb_control_frame_t, rb_iseq_constant_body, rb_iseq_variable};
        const BASE: usize = 0x1000_0000;
        const VARIABLE: usize = BASE + 0x100;
        let word = std::mem::size_of::<usize>();

        // Instructions at 0, 2, and 3 are on lines 11, 9, and 14. Each slot has the line of the
        // previous instruction in its top 16 bits, and slot 0 has the last one's.
        let mut memory = FakeMemory::new(BASE, 0x1000);
        for (slot, delta) in [(0, 4i16), (2, 1), (3, -1)] {
            let insn = 0xabcd | (0x7fff << 32) | ((delta as u16 as usize) << 48);
            memory.write_word(BASE + slot * word, insn);
        }
        memory.write_u32(VARIABLE + std::mem::size_of::<rb_iseq_variable>(), 5);

        let mut iseq: rb_iseq_constant_body = unsafe { std::mem::zeroed() };
        iseq.iseq_encoded = BASE as *mut _;
        iseq.location.first_lineno = 10;
        iseq.variable = VARIABLE as *mut _;
        iseq.set_insns_info_packed(true);
        if sizes_overflowed {
            iseq.set_sizes_overflowed(true);
        } else {
            iseq.set_iseq_size_packed(5);
        }
        let mut cfp: rb_control_frame_t = unsafe { std::mem::zeroed() };
        cfp.pc = (BASE + pc_words * word) as *const _;

        let lineno = ruby_version::ruby_4_1_0::get_lineno(&iseq, &cfp, &memory).ok();
        assert_eq!(lineno, expected);
    }

    #[rstest]
    #[case::pc_at_start(0, 2)]
    #[case::first_loop_body(14, 4)]
    #[case::second_loop_condition(48, 7)]
    #[case::sum(56, 10)]
    #[case::pc_at_end(59, 11)]
    fn test_get_lineno_unpacked_4_1_0(#[case] pc_words: usize, #[case] expected: usize) {
        use bindings::ruby_4_1_0::{
            iseq_insn_info_entry, rb_control_frame_t, rb_iseq_constant_body,
        };
        const BASE: usize = 0x1000_0000;
        // Not a multiple of 8, so that the index table needs padding
        const NODE_IDS_SIZE: usize = 13;
        let entry_size = std::mem::size_of::<iseq_insn_info_entry>();

        let positions: Vec<usize> = WORK_LINE_TABLE.iter().map(|e| e.0 as usize).collect();
        let table = build_succ_index_table(59, &positions);
        let table_offset = (8 + positions.len() * entry_size + NODE_IDS_SIZE).next_multiple_of(8);
        let mut memory = FakeMemory::new(BASE, table_offset + table.len());
        memory.write_u32(BASE, positions.len() as u32);
        memory.write_u32(BASE + 4, NODE_IDS_SIZE as u32);
        for (i, (_, line_no)) in WORK_LINE_TABLE.iter().enumerate() {
            memory.write_u32(BASE + 8 + i * entry_size, *line_no);
        }
        memory.bytes[table_offset..].copy_from_slice(&table);

        let mut iseq: rb_iseq_constant_body = unsafe { std::mem::zeroed() };
        iseq.iseq_encoded = 0x2000_0000 as *mut _;
        iseq.set_iseq_size_packed(59);
        iseq.insns_info.info = BASE as *const _;
        let mut cfp: rb_control_frame_t = unsafe { std::mem::zeroed() };
        cfp.pc = (0x2000_0000 + pc_words * std::mem::size_of::<usize>()) as *const _;

        let lineno = ruby_version::ruby_4_1_0::get_lineno(&iseq, &cfp, &memory).unwrap();
        assert_eq!(lineno, expected);
    }

    #[test]
    fn test_zjit_frame_4_1_0() {
        use bindings::ruby_4_1_0::{imemo_type_imemo_iseq, imemo_type_imemo_ment};
        use ruby_version::ruby_4_1_0::zjit_frame;
        const BASE: usize = 0x1000_0000;
        const T_IMEMO: usize = 0x1a;
        let word = std::mem::size_of::<usize>();
        let (jit_return, jit_frame, iseq) = (BASE + 0x100, BASE + 0x200, BASE + 0x300);

        let mut memory = FakeMemory::new(BASE, 0x1000);
        memory.write_word(jit_return - word, jit_frame);
        memory.write_word(jit_frame, 0x5678);
        memory.write_word(jit_frame + word, iseq);
        memory.write_word(iseq, T_IMEMO | (imemo_type_imemo_iseq as usize) << 12);

        assert_eq!(zjit_frame(jit_return, &memory), Some((0x5678, iseq)));
        assert_eq!(zjit_frame(0, &memory), None); // interpreter frame
        assert_eq!(zjit_frame(1, &memory), None); // C frame
        assert_eq!(zjit_frame(jit_return + 4, &memory), None); // YJIT return address

        memory.write_word(iseq, T_IMEMO | (imemo_type_imemo_ment as usize) << 12);
        assert_eq!(zjit_frame(jit_return, &memory), None);
    }

    #[test]
    fn test_get_symbol_string_4_1_0() {
        use bindings::ruby_4_1_0::ruby_id_types_RUBY_ID_SCOPE_SHIFT;
        use ruby_version::ruby_4_1_0::get_symbol_string;
        const BASE: usize = 0x1000_0000;
        const SERIAL: usize = 512 + 3;
        let word = std::mem::size_of::<usize>();
        let (dir_object, dir, entries) = (BASE + 0x100, BASE + 0x200, BASE + 0x300);
        let (bucket_object, bucket) = (BASE + 0x400, BASE + 0x500);

        let mut memory = FakeMemory::new(BASE, 0x1000);
        memory.write_u32(BASE, SERIAL as u32 + 1); // next_id
        memory.write_word(BASE + 2 * word, dir_object); // ids
        memory.write_word(dir_object + 4 * word, dir); // RTypedData.data
        memory.write_word(dir, 3); // capa
        memory.write_word(dir + word, entries);
        memory.write_word(entries + word, bucket_object); // The third bucket is empty
        memory.write_word(bucket_object + 4 * word, bucket);
        // Skip the darray's size and capacity, and then three (sym, str) pairs
        memory.write_word(bucket + (2 + 3 * 2 + 1) * word, 0x5678);

        let id = |serial: usize| serial << ruby_id_types_RUBY_ID_SCOPE_SHIFT;
        assert_eq!(
            get_symbol_string(BASE, id(SERIAL), &memory).unwrap(),
            0x5678
        );
        assert!(get_symbol_string(BASE, id(SERIAL + 1), &memory).is_err());
        memory.write_u32(BASE, u32::MAX);
        assert!(get_symbol_string(BASE, id(2 * 512), &memory).is_err()); // empty bucket
        assert!(get_symbol_string(BASE, id(3 * 512), &memory).is_err()); // past the directory
    }

    /// Writes an imemo of `imemo_type` at `addr` whose first field after the flags is `field`
    fn write_imemo(memory: &mut FakeMemory, addr: usize, imemo_type: u32, field: usize) {
        use bindings::ruby_4_0_7::ruby_fl_ushift_RUBY_FL_USHIFT;
        let word = std::mem::size_of::<usize>();
        memory.write_word(addr, (imemo_type as usize) << ruby_fl_ushift_RUBY_FL_USHIFT);
        memory.write_word(addr + word, field);
    }

    #[rstest]
    #[case::method_entry(true)]
    // A method that has used $~ or $_ keeps an svar, wrapping its method entry, in the slot
    #[case::svar(false)]
    fn test_locate_method_entry_in_local_env(#[case] direct: bool) {
        use bindings::ruby_4_0_7::{imemo_type_imemo_ment, imemo_type_imemo_svar};
        const BASE: usize = 0x1000_0000;
        const VM_ENV_FLAG_LOCAL: usize = 0x2;
        let word = std::mem::size_of::<usize>();
        let ep = BASE + 10 * word;
        let cme = BASE + 0x100;
        let svar = BASE + 0x200;

        let mut memory = FakeMemory::new(BASE, 0x1000);
        memory.write_word(ep, VM_ENV_FLAG_LOCAL); // ep[0]: flags
        memory.write_word(ep - word, 0); // ep[-1]: specval, the block handler in a local env
        memory.write_word(ep - 2 * word, if direct { cme } else { svar }); // ep[-2]: me_cref
        write_imemo(&mut memory, cme, imemo_type_imemo_ment, 0);
        write_imemo(&mut memory, svar, imemo_type_imemo_svar, cme);

        let found =
            ruby_version::ruby_4_0_7::locate_method_entry(&(ep as *const usize), &memory).unwrap();
        assert_eq!(found, cme);
    }

    #[test]
    fn test_locate_method_entry_in_block_env() {
        use bindings::ruby_4_0_7::imemo_type_imemo_ment;
        const BASE: usize = 0x1000_0000;
        let word = std::mem::size_of::<usize>();
        let block_ep = BASE + 10 * word;
        let method_ep = BASE + 20 * word;
        let cme = BASE + 0x100;

        // A block's env points at its method's env, which holds the method entry. Ruby would
        // walk up to it; rbspy doesn't, so the block keeps its own label.
        let mut memory = FakeMemory::new(BASE, 0x1000);
        memory.write_word(block_ep, 0); // flags: not local
        memory.write_word(block_ep - word, method_ep | 0x1); // specval: guarded prev ep
        memory.write_word(block_ep - 2 * word, 0);
        memory.write_word(method_ep, 0x2);
        memory.write_word(method_ep - 2 * word, cme);
        write_imemo(&mut memory, cme, imemo_type_imemo_ment, 0);

        let found =
            ruby_version::ruby_4_0_7::locate_method_entry(&(block_ep as *const usize), &memory)
                .unwrap();
        assert_eq!(found, 0);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_1() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_1::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_2() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_2::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_3() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_3::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_4() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_4::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_5() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_5::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_6() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_6::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_7() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_7::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_8() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_8::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_9() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_9::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_10() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_10::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_11() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_11::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_12() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_12::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_13() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_13::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_3_14() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_3_14::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_0() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_0::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_1() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_1::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_2() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_2::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_3() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_3::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_4() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_4::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_5() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_5::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_complex_3_3_0() {
        let source = coredump_complex_3_3_0();
        let vm_addr = 0x7f4c41ff4988;
        let global_symbols_addr = Some(0x7f4c41fe3c60);
        let stack_trace = ruby_version::ruby_3_3_0::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(
            real_complex_trace_with_classes_3_3_0(),
            stack_trace.unwrap().trace
        );
    }

    #[test]
    fn test_get_ruby_stack_trace_complex_3_4_5() {
        let source = coredump_complex_3_4_5();
        let vm_addr = 0x7fbd67ab5390;
        let global_symbols_addr = Some(0x7fbd67aa3dc0);
        let stack_trace = ruby_version::ruby_3_4_5::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(
            real_complex_trace_with_classes_3_4_5(),
            stack_trace.unwrap().trace
        );
    }

    fn sample_complex_3_4_5(
        source: &impl crate::core::process::ProcessMemory,
        cache: &mut crate::core::types::StackScannerCache,
    ) -> Vec<StackFrame> {
        ruby_version::ruby_3_4_5::get_stack_trace(
            0,
            0x7fbd67ab5390,
            Some(0x7fbd67aa3dc0),
            source,
            0,
            false,
            cache,
        )
        .unwrap()
        .unwrap()
        .trace
    }

    struct FilteredDump<'a, F>(&'a CoreDump, F);

    impl<F> crate::core::process::ProcessMemory for FilteredDump<'_, F>
    where
        F: Fn(&mut [u8]) -> Result<(), remoteprocess::Error>,
    {
        fn read(&self, addr: usize, buf: &mut [u8]) -> Result<(), remoteprocess::Error> {
            self.0.read(addr, buf)?;
            (self.1)(buf)
        }
    }

    #[test]
    fn test_cache_refreshes_temporary_class_names() {
        use bindings::ruby_3_4_5::RClass_and_rb_classext_t;
        use std::mem::{offset_of, size_of};

        let source = coredump_complex_3_4_5();
        let mut cache = Default::default();
        let temporary = FilteredDump(&source, |buf: &mut [u8]| {
            if buf.len() == size_of::<RClass_and_rb_classext_t>() {
                buf[offset_of!(RClass_and_rb_classext_t, classext._bitfield_1)] &= !1;
            } else if buf == b"Kernel" || buf == b"ClassA" {
                buf.copy_from_slice(b"temp_a");
            }
            Ok(())
        });
        let first = sample_complex_3_4_5(&temporary, &mut cache);
        assert_eq!(first[0].name, "temp_a#sleep [c function]");
        assert_eq!(first[3].name, "temp_a#hello");
        let second = sample_complex_3_4_5(&source, &mut cache);
        assert_eq!(second[0].name, "Kernel#sleep [c function]");
        assert_eq!(second[3].name, "ClassA#hello");
    }

    #[test]
    fn test_cfunc_cache_retries_failed_classpath() {
        let source = coredump_complex_3_4_5();
        let mut cache = Default::default();
        let missing_class = FilteredDump(&source, |buf: &mut [u8]| {
            if buf == b"Kernel" {
                return Err(remoteprocess::Error::Other("unreadable class name".into()));
            }
            Ok(())
        });
        let first = sample_complex_3_4_5(&missing_class, &mut cache);
        assert_eq!(first[0].name, "sleep [c function]");
        let second = sample_complex_3_4_5(&source, &mut cache);
        assert_eq!(second[0].name, "Kernel#sleep [c function]");
    }

    #[rstest]
    #[case::relative(false)]
    #[case::absolute(true)]
    fn test_frame_cache_retries_failed_path(#[case] absolute: bool) {
        let source = coredump_complex_3_4_5();
        let mut cache = Default::default();
        let expected = real_complex_trace_with_classes_3_4_5();
        let i = expected
            .iter()
            .position(|f| f.name == "InstanceMethod#work")
            .unwrap();
        let missing = if absolute {
            expected[i].absolute_path.as_ref().unwrap()
        } else {
            &expected[i].relative_path
        };
        let missing_path = FilteredDump(&source, |buf: &mut [u8]| {
            if buf == missing.as_bytes() {
                return Err(remoteprocess::Error::Other("unreadable path".into()));
            }
            Ok(())
        });
        let first = sample_complex_3_4_5(&missing_path, &mut cache);
        if absolute {
            assert_eq!(first[i].relative_path, expected[i].relative_path);
            assert_eq!(first[i].absolute_path, None);
        } else {
            assert_eq!(first[i].relative_path, "FAILED");
        }
        let second = sample_complex_3_4_5(&source, &mut cache);
        assert_eq!(second[i], expected[i]);
    }

    #[rstest]
    #[case::label(true)]
    #[case::path(false)]
    fn test_frame_cache_detects_recycled_iseq(#[case] label: bool) {
        use bindings::ruby_3_4_5::rb_iseq_constant_body;
        use std::mem::{offset_of, size_of};

        let source = coredump_complex_3_4_5();
        let mut cache = Default::default();
        let expected = real_complex_trace_with_classes_3_4_5();
        let label_offset = offset_of!(rb_iseq_constant_body, location.label);
        let changed_offset = if label {
            label_offset
        } else {
            offset_of!(rb_iseq_constant_body, location.pathobj)
        };
        let other_label = std::cell::Cell::new(None);
        let old_iseqs = FilteredDump(&source, |buf: &mut [u8]| {
            if buf.len() == size_of::<rb_iseq_constant_body>() {
                let word = size_of::<usize>();
                let ptr: [u8; size_of::<usize>()] =
                    buf[label_offset..label_offset + word].try_into().unwrap();
                let ptr = other_label.get().unwrap_or(ptr);
                other_label.set(Some(ptr));
                buf[changed_offset..changed_offset + word].copy_from_slice(&ptr);
            }
            Ok(())
        });
        let first = sample_complex_3_4_5(&old_iseqs, &mut cache);
        if label {
            assert!(first.iter().zip(&expected).any(|(a, b)| a.name != b.name));
        } else {
            assert!(first
                .iter()
                .zip(&expected)
                .any(|(a, b)| a.relative_path != b.relative_path));
        }
        let second = sample_complex_3_4_5(&source, &mut cache);
        assert_eq!(second, expected);
    }

    #[test]
    fn test_frame_cache_detects_recycled_iseq_with_same_pointers() {
        use bindings::ruby_3_4_5::rb_iseq_constant_body;
        use std::mem::{offset_of, size_of};

        let source = coredump_complex_3_4_5();
        let mut cache = Default::default();
        let expected = real_complex_trace_with_classes_3_4_5();
        let i = expected
            .iter()
            .position(|f| f.name == "InstanceMethod#work")
            .unwrap();
        let path = &expected[i].relative_path;
        let old_path = "x".repeat(path.len());
        let old_iseqs = FilteredDump(&source, |buf: &mut [u8]| {
            if buf.len() == size_of::<rb_iseq_constant_body>() {
                buf[offset_of!(rb_iseq_constant_body, location.code_location.end_pos.column)] ^= 1;
            } else if buf == path.as_bytes() {
                buf.copy_from_slice(old_path.as_bytes());
            }
            Ok(())
        });
        let first = sample_complex_3_4_5(&old_iseqs, &mut cache);
        assert_eq!(first[i].relative_path, old_path);
        let second = sample_complex_3_4_5(&source, &mut cache);
        assert_eq!(second, expected);
    }

    #[rstest]
    #[case::c_function(0, "Kernel#sleep [c function]", true)]
    #[case::frame(3, "ClassA#hello", true)]
    #[case::class_path(3, "ClassA#hello", false)]
    fn test_caches_detect_recycled_method(
        #[case] i: usize,
        #[case] expected_name: &str,
        #[case] readable_paths: bool,
    ) {
        use bindings::ruby_3_4_5::rb_method_entry_struct;
        use std::mem::{offset_of, size_of};

        const WORD: usize = size_of::<usize>();
        let defined_class = |buf: &[u8]| -> Option<usize> {
            let word = |i: usize| usize::from_ne_bytes(buf[i..i + WORD].try_into().unwrap());
            (buf.len() == size_of::<rb_method_entry_struct>() && word(0) & 0xf01f == 0x601a)
                .then(|| word(offset_of!(rb_method_entry_struct, defined_class)))
        };

        let source = coredump_complex_3_4_5();
        let classes = std::cell::RefCell::new(Vec::new());
        let recorder = FilteredDump(&source, |buf: &mut [u8]| {
            if let Some(class) = defined_class(buf) {
                if !classes.borrow().contains(&class) {
                    classes.borrow_mut().push(class);
                }
            }
            Ok(())
        });
        let expected = sample_complex_3_4_5(&recorder, &mut Default::default());
        assert_eq!(expected[i].name, expected_name);

        let classes = classes.into_inner();
        let old_methods = FilteredDump(&source, |buf: &mut [u8]| {
            if let Some(class) = defined_class(buf) {
                let other = if class == classes[0] {
                    classes[1]
                } else {
                    classes[0]
                };
                let offset = offset_of!(rb_method_entry_struct, defined_class);
                buf[offset..offset + WORD].copy_from_slice(&other.to_ne_bytes());
            } else if !readable_paths && buf == expected[i].relative_path.as_bytes() {
                return Err(remoteprocess::Error::Other("unreadable path".into()));
            }
            Ok(())
        });
        let mut cache = Default::default();
        let first = sample_complex_3_4_5(&old_methods, &mut cache);
        assert_ne!(first[i].name, expected_name);
        let second = sample_complex_3_4_5(&source, &mut cache);
        assert_eq!(second[i], expected[i]);
    }

    #[test]
    fn test_get_ruby_stack_trace_cache_consistency_complex_3_4_5() {
        let source = coredump_complex_3_4_5();
        let mut cache = Default::default();
        let first = sample_complex_3_4_5(&source, &mut cache);
        let second = sample_complex_3_4_5(&source, &mut cache);
        assert_eq!(real_complex_trace_with_classes_3_4_5(), first);
        assert_eq!(first, second);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_6() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_6::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_7() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_7::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_8() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_8::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_9() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_9::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_10() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_10::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_11() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_11::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_12() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_12::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_3_4_13() {
        let source = coredump_3_3_0();
        let vm_addr = 0x7f43435f4988;
        let global_symbols_addr = Some(0x7f43435e3c60);
        let stack_trace = ruby_version::ruby_3_4_13::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap();
        assert_eq!(real_stack_trace_3_3_0(), stack_trace.unwrap().trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_4_0_0() {
        let source = coredump_4_0_0();
        let vm_addr = 0x7fa56b875738;
        let global_symbols_addr = Some(0x7fa56b862b50);
        let stack_trace = ruby_version::ruby_4_0_0::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_4_0_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_4_0_1() {
        let source = coredump_4_0_0();
        let vm_addr = 0x7fa56b875738;
        let global_symbols_addr = Some(0x7fa56b862b50);
        let stack_trace = ruby_version::ruby_4_0_1::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_4_0_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_4_0_2() {
        let source = coredump_4_0_0();
        let vm_addr = 0x7fa56b875738;
        let global_symbols_addr = Some(0x7fa56b862b50);
        let stack_trace = ruby_version::ruby_4_0_2::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_4_0_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_4_0_3() {
        let source = coredump_4_0_0();
        let vm_addr = 0x7fa56b875738;
        let global_symbols_addr = Some(0x7fa56b862b50);
        let stack_trace = ruby_version::ruby_4_0_3::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_4_0_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_4_0_4() {
        let source = coredump_4_0_0();
        let vm_addr = 0x7fa56b875738;
        let global_symbols_addr = Some(0x7fa56b862b50);
        let stack_trace = ruby_version::ruby_4_0_4::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_4_0_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_4_0_5() {
        let source = coredump_4_0_0();
        let vm_addr = 0x7fa56b875738;
        let global_symbols_addr = Some(0x7fa56b862b50);
        let stack_trace = ruby_version::ruby_4_0_5::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_4_0_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_4_0_6() {
        let source = coredump_4_0_0();
        let vm_addr = 0x7fa56b875738;
        let global_symbols_addr = Some(0x7fa56b862b50);
        let stack_trace = ruby_version::ruby_4_0_6::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_4_0_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_4_0_7() {
        let source = coredump_4_0_0();
        let vm_addr = 0x7fa56b875738;
        let global_symbols_addr = Some(0x7fa56b862b50);
        let stack_trace = ruby_version::ruby_4_0_7::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_4_0_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_4_0_8() {
        let source = coredump_4_0_0();
        let vm_addr = 0x7fa56b875738;
        let global_symbols_addr = Some(0x7fa56b862b50);
        let stack_trace = ruby_version::ruby_4_0_8::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_4_0_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_4_0_9() {
        let source = coredump_4_0_0();
        let vm_addr = 0x7fa56b875738;
        let global_symbols_addr = Some(0x7fa56b862b50);
        let stack_trace = ruby_version::ruby_4_0_9::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_4_0_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_4_0_10() {
        let source = coredump_4_0_0();
        let vm_addr = 0x7fa56b875738;
        let global_symbols_addr = Some(0x7fa56b862b50);
        let stack_trace = ruby_version::ruby_4_0_10::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_4_0_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_4_1_0() {
        let source = coredump_4_1_0();
        let vm_addr = 0x7fe94d33ae38;
        let global_symbols_addr = Some(0x7fe94d323110);
        let stack_trace = ruby_version::ruby_4_1_0::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_stack_trace_4_1_0(), stack_trace.trace);
    }

    #[test]
    fn test_get_ruby_stack_trace_complex_4_1_0() {
        let source = coredump_complex_4_1_0();
        let vm_addr = 0x7fca4813ae38;
        let global_symbols_addr = Some(0x7fca48123110);
        let stack_trace = ruby_version::ruby_4_1_0::get_stack_trace::<CoreDump>(
            0,
            vm_addr,
            global_symbols_addr,
            &source,
            0,
            false,
            &mut Default::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(real_complex_trace_with_classes_4_1_0(), stack_trace.trace);
    }

    #[rstest]
    #[case::no_class_not_singleton("", "foo", false, "foo")]
    #[case::class_not_singleton("ClassA", "foo", false, "ClassA#foo")]
    #[case::class_with_singleton("ClassA", "foo", true, "ClassA.foo")]
    #[case::empty_returns_empty("", "", false, "")]
    fn test_qualified_method_name(
        #[case] class_path: &str,
        #[case] method_name: &str,
        #[case] singleton: bool,
        #[case] expected: &str,
    ) {
        let qualified =
            ruby_version::ruby_3_3_0::qualified_method_name(class_path, method_name, singleton);
        assert_eq!(expected.to_string(), qualified);
    }
    #[rstest]
    #[case::no_class_uses_label("", "block in foo", "foo", "foo", false, "block in foo")]
    #[case::no_method_uses_label("", "block in foo", "foo", "", false, "block in foo")]
    #[case::no_class_no_base_label_no_method_uses_label(
        "",
        "block in foo",
        "",
        "",
        false,
        "block in foo"
    )]
    #[case::class_uses_label_prefix(
        "ClassA",
        "block in foo",
        "foo",
        "foo",
        false,
        "block in ClassA#foo"
    )]
    #[case::class_uses_label_prefix_singleton(
        "ClassA",
        "block in foo",
        "foo",
        "foo",
        true,
        "block in ClassA.foo"
    )]
    fn test_profile_frame_full_label(
        #[case] class_path: &str,
        #[case] label: &str,
        #[case] base_label: &str,
        #[case] method_name: &str,
        #[case] singleton: bool,
        #[case] expected: &str,
    ) {
        let full_label = ruby_version::ruby_3_3_0::profile_frame_full_label(
            class_path,
            label,
            base_label,
            method_name,
            singleton,
        );
        assert_eq!(expected.to_string(), full_label);
    }
}
