//! Frame-coordinate conversions for the native controls.

pub(super) fn clamp_global(request: u64, count: u64) -> u64 {
    request.min(count.saturating_sub(1))
}

pub(super) fn step(global: u64, by: i64, count: u64) -> u64 {
    clamp_global(global.saturating_add_signed(by), count)
}

/// Remap a source exposure against a validated, nonempty half-open trim.
pub(super) fn anchor_global(start: u64, trim_in: u32, trim_out: u32, local: u32) -> u64 {
    start + u64::from(local.clamp(trim_in, trim_out - 1) - trim_in)
}

pub(super) fn frame<T: std::str::FromStr>(text: &str, label: &str) -> Result<T, String> {
    text.trim()
        .parse()
        .map_err(|_| format!("{label} must be a non-negative whole frame number."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seek_and_step_stop_at_the_last_exposure_not_the_exclusive_end() {
        assert_eq!(clamp_global(0, 144), 0);
        assert_eq!(clamp_global(144, 144), 143);
        assert_eq!(clamp_global(u64::MAX, 144), 143);
        assert_eq!(step(0, -1, 144), 0);
        assert_eq!(step(71, 1, 144), 72);
        assert_eq!(step(72, -1, 144), 71);
        assert_eq!(step(143, 1, 144), 143);
        assert_eq!(step(0, 1, 1), 0);
    }

    #[test]
    fn edit_anchor_keeps_source_exposure_even_when_its_shot_moves_or_trims() {
        assert_eq!(anchor_global(72, 10, 20, 14), 76);
        assert_eq!(anchor_global(0, 10, 20, 14), 4);
        assert_eq!(anchor_global(72, 15, 20, 14), 72);
        assert_eq!(anchor_global(72, 10, 14, 14), 75);
        assert_eq!(anchor_global(67, 10, 20, 10), 67);
    }

    #[test]
    fn native_text_fields_reject_non_integer_and_overflow_without_coercion() {
        assert_eq!(frame::<u32>(" 72 ", "Trim out"), Ok(72));
        assert_eq!(
            frame::<u64>("4294967296", "Global frame"),
            Ok(4_294_967_296)
        );
        assert_eq!(
            frame::<u32>("4294967296", "Trim out"),
            Err("Trim out must be a non-negative whole frame number.".into())
        );
        for invalid in ["", "-1", "1.5", "1e2"] {
            assert_eq!(
                frame::<u64>(invalid, "Global frame"),
                Err("Global frame must be a non-negative whole frame number.".into())
            );
        }
    }
}
