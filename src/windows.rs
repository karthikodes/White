//! The few things that only Windows itself can say or do. Nothing else in this program is unsafe there.

use std::ffi::c_void;
use std::os::windows::io::AsRawHandle;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetHandleInformation(handle: *mut c_void, which: u32, to: u32) -> i32;
    fn GetTimeZoneInformation(zone: *mut Zone) -> u32;
}

#[repr(C)]
#[derive(Default)]
struct Zone {
    /// Minutes to add to the time here to get UTC. The two others come on top, in winter and in summer.
    bias: i32,
    winter_name: [u16; 32],
    winter_from: [u16; 8],
    winter: i32,
    summer_name: [u16; 32],
    summer_from: [u16; 8],
    summer: i32,
}

/// How many seconds the clock here is ahead of UTC now.
pub fn ahead_of_utc() -> i64 {
    let mut z = Zone::default();
    // Safe: it only fills what it is given, and `Zone` is laid out as Windows describes it.
    let season = unsafe { GetTimeZoneInformation(&mut z) };
    let more = match season {
        1 => z.winter,
        2 => z.summer,
        _ => 0,
    };
    -i64::from(z.bias + more) * 60
}

/// A program that is started gets everything that this one may pass on, and that includes the output of whoever started
/// this one. An agent that reads what `white draw` says to its end would then wait until White itself ends.
pub fn keep_our_output_to_ourselves() {
    const PASS_ON: u32 = 1;
    for h in [std::io::stdin().as_raw_handle(), std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()] {
        // Safe: it only changes a mark on a handle of our own, and says no to one that is none.
        unsafe { SetHandleInformation(h, PASS_ON, 0) };
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_clock_is_at_most_fourteen_hours_away_from_utc() {
        assert!((-12 * 3600..=14 * 3600).contains(&super::ahead_of_utc()));
        assert_eq!(std::mem::size_of::<super::Zone>(), 172);
    }
}
