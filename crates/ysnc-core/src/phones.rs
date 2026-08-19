//! Phone comparison, mirroring `backend/app/phones.py`.
//!
//! Sendblue reports the approver in E.164 while people type contacts however
//! they like, so numbers are compared on their digits by suffix.

const MIN_SUFFIX: usize = 7;
const MAX_SUFFIX: usize = 10;

pub fn digits(raw: &str) -> String {
    raw.chars().filter(|c| c.is_ascii_digit()).collect()
}

pub fn same_phone(left: &str, right: &str) -> bool {
    let a = digits(left);
    let b = digits(right);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let width = a.len().min(b.len()).min(MAX_SUFFIX);
    if width < MIN_SUFFIX {
        return a == b;
    }
    a[a.len() - width..] == b[b.len() - width..]
}

pub fn any_matches<S: AsRef<str>>(sender: &str, candidates: &[S]) -> bool {
    candidates
        .iter()
        .any(|candidate| same_phone(sender, candidate.as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting_does_not_matter() {
        assert!(same_phone("+15555550123", "+1 (555) 555-0123"));
        assert!(same_phone("15555550123", "5555550123"));
    }

    #[test]
    fn different_numbers_do_not_match() {
        assert!(!same_phone("+15555550123", "+15555559999"));
        assert!(!same_phone("+15555550123", ""));
        assert!(!same_phone("", ""));
    }

    #[test]
    fn matches_against_a_group() {
        let members = vec!["+15555550111".to_string(), "+15555550222".to_string()];
        assert!(any_matches("+1 555 555 0222", &members));
        assert!(!any_matches("+15555550333", &members));
    }
}
