//! Linux startup checks run before creating a window or graphics context.

pub fn check_account() -> Result<(), &'static str> {
    let status = std::fs::read("/proc/self/status")
        .map_err(|_| "Cannot read /proc/self/status to verify the desktop account.")?;
    validate_uids(&status)
}

fn validate_uids(status: &[u8]) -> Result<(), &'static str> {
    // The process name may contain arbitrary bytes. Decode only the UID row.
    let mut ids = status
        .split(|&byte| byte == b'\n')
        .find_map(|line| line.strip_prefix(b"Uid:"))
        .and_then(|line| std::str::from_utf8(line).ok())
        .ok_or("Missing user identity in /proc/self/status.")?
        .split_ascii_whitespace();
    // Real, effective, saved and filesystem UIDs must all be unprivileged.
    for _ in 0..4 {
        match ids.next().and_then(|id| id.parse::<u32>().ok()) {
            Some(0) => {
                return Err("Run RustLTM as a regular desktop user, without root privileges.");
            }
            Some(_) => (),
            None => return Err("Invalid user identity in /proc/self/status."),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_regular_account_with_non_utf8_name() {
        assert_eq!(
            validate_uids(b"Name:\t\xff\nUid:\t1000\t1000\t1000\t1000\n"),
            Ok(())
        );
    }

    #[test]
    fn refuses_root_and_saved_privileges() {
        for row in ["0 0 0 0", "0 1 1 1", "1 0 1 1", "1 1 0 1", "1 1 1 0"] {
            assert!(validate_uids(format!("Uid: {row}").as_bytes()).is_err());
        }
    }

    #[test]
    fn fails_closed_on_missing_or_invalid_identity() {
        for row in ["", "Gid: 1 1 1 1", "Uid: 1 1", "Uid: 1 x 1 1"] {
            assert!(validate_uids(row.as_bytes()).is_err());
        }
    }
}
