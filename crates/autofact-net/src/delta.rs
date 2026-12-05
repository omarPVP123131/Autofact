//! Bounded line replacements on canonical save text, never unchecked in-place mutation.
use crate::MAX_FRAME;
pub const MAX_LINES: usize = 65536;
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub base: u64,
    pub result: u64,
    pub lines: u32,
    pub changes: Vec<(u32, String)>,
}
pub fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    })
}
impl Patch {
    pub fn between(old: &str, new: &str) -> Option<Self> {
        if old.len() > MAX_FRAME || new.len() > MAX_FRAME {
            return None;
        }
        let a: Vec<_> = old.split('\n').collect();
        let b: Vec<_> = new.split('\n').collect();
        if a.len() > MAX_LINES || b.len() > MAX_LINES {
            return None;
        }
        Some(Self {
            base: hash(old),
            result: hash(new),
            lines: b.len() as u32,
            changes: b
                .iter()
                .enumerate()
                .filter(|(i, line)| a.get(*i) != Some(line))
                .map(|(i, line)| (i as u32, (*line).into()))
                .collect(),
        })
    }
    pub fn valid(&self) -> bool {
        self.lines > 0
            && self.lines as usize <= MAX_LINES
            && self.changes.len() <= self.lines as usize
            && self.changes.windows(2).all(|w| w[0].0 < w[1].0)
            && self
                .changes
                .iter()
                .all(|(i, s)| *i < self.lines && !s.contains('\n'))
            && self.changes.iter().map(|(_, s)| s.len() + 8).sum::<usize>() <= MAX_FRAME
    }
    pub fn apply(&self, old: &str) -> Result<String, String> {
        if !self.valid() || old.len() > MAX_FRAME || hash(old) != self.base {
            return Err("Base delta inválida".into());
        }
        let mut lines: Vec<_> = old.split('\n').take(MAX_LINES + 1).collect();
        if lines.len() > MAX_LINES {
            return Err("Demasiadas líneas".into());
        }
        let old_len = lines.len();
        lines.resize(self.lines as usize, "");
        // All added lines must be explicitly present, not silently invented as empty.
        if (old_len..self.lines as usize).any(|i| {
            self.changes
                .binary_search_by_key(&(i as u32), |(n, _)| *n)
                .is_err()
        }) {
            return Err("Delta incompleto".into());
        }
        for (i, s) in &self.changes {
            lines[*i as usize] = s;
        }
        let bytes = lines.iter().map(|s| s.len()).sum::<usize>() + lines.len().saturating_sub(1);
        if bytes > MAX_FRAME {
            return Err("Mundo delta demasiado grande".into());
        }
        let result = lines.join("\n");
        if hash(&result) != self.result {
            return Err("Hash delta inválido".into());
        }
        Ok(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_insertions_deletions_unicode_and_empty_roundtrip() {
        for a in ["", "uno\ndos\n", "fábrica ñ\nfoo\nbar"] {
            for b in ["", "uno\nTRES\n", "fábrica 世界\n", "1\n2\n3\n4"] {
                let p = Patch::between(a, b).unwrap();
                assert_eq!(p.apply(a).unwrap(), b);
                let mut bad = p;
                bad.result ^= 1;
                assert!(bad.apply(a).is_err());
            }
        }
    }
    #[test]
    fn malformed_and_wrong_base_are_rejected_without_publication() {
        let p = Patch::between("a\nb", "a\nc").unwrap();
        assert!(p.apply("x\nb").is_err());
        let mut bad = p.clone();
        bad.changes.push((0, "x".into()));
        assert!(!bad.valid());
        let mut bad = p.clone();
        bad.changes[0].0 = bad.lines;
        assert!(!bad.valid());
        let mut bad = p;
        bad.changes[0].1 = "a\nb".into();
        assert!(!bad.valid());
        assert!(Patch::between("a", &"x\n".repeat(MAX_LINES)).is_none());
    }
    #[test]
    fn stationary_factory_patch_is_small() {
        let a = "BELT 1 2 E none\n".repeat(10000);
        let p = Patch::between(&a, &a).unwrap();
        assert!(p.changes.is_empty());
        assert_eq!(p.apply(&a).unwrap(), a);
    }
}
