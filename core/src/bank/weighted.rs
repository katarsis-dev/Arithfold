use super::Row;
use caseless::Caseless;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Copy, Debug)]
pub struct Weights {
    pub currency: [u8; 3],
    pub minimum: u8,
    pub identifier: u8,
    pub party: u8,
    pub amount: u8,
    pub date: u8,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Score {
    pub identifier: u8,
    pub party: u8,
    pub amount: u8,
    pub date: u8,
    pub total: u16,
    pub minimum: u8,
}

pub(super) fn normalized(s: &str) -> impl Iterator<Item = char> + '_ {
    s.nfkc().default_case_fold().filter(|c| c.is_alphanumeric())
}
// Sorted unique Unicode bigrams. A singleton is distinct from any pair.
fn grams(s: &str) -> Vec<(char, char)> {
    let mut chars = normalized(s);
    let Some(mut prev) = chars.next() else {
        return vec![];
    };
    let mut result = Vec::new();
    for c in chars {
        result.push((prev, c));
        prev = c;
    }
    if result.is_empty() {
        result.push((prev, '\0'))
    }
    result.sort_unstable();
    result.dedup();
    result
}
fn points(a: &str, b: &str, weight: u8) -> u8 {
    if weight == 0 {
        return 0;
    }
    let (x, y) = (grams(a), grams(b));
    if x.is_empty() || y.is_empty() {
        return 0;
    }
    let (mut i, mut j, mut common) = (0, 0, 0);
    while i < x.len() && j < y.len() {
        match x[i].cmp(&y[j]) {
            std::cmp::Ordering::Equal => {
                i += 1;
                j += 1;
                common += 1
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    (usize::from(weight) * 2 * common / (x.len() + y.len())) as u8
}
impl Weights {
    // The signed currency, date and capacity window index is the eligibility gate.
    pub(super) fn score(self, a: &Row, b: &Row) -> Score {
        let identifier = points(&a.reference, &b.reference, self.identifier);
        let party = points(
            a.party.as_deref().unwrap_or(&a.note),
            b.party.as_deref().unwrap_or(&b.note),
            self.party,
        );
        let total = [identifier, party, self.amount, self.date]
            .into_iter()
            .map(u16::from)
            .sum();
        Score {
            identifier,
            party,
            amount: self.amount,
            date: self.date,
            total,
            minimum: self.minimum,
        }
    }
}
