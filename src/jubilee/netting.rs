//! Multilateral obligation netting (ISO 20022 / CBPR+ batch-clearing pass).
//!
//! Pure and deterministic: the same set of obligations always yields the same
//! residuals and digest, independent of input order. Gross obligations are
//! preserved by the caller; this module only computes residuals.

use std::collections::BTreeMap;

use super::canonical::{hash_parts, put_len_prefixed, put_u32, put_u64, Hash32, TAG_NETTING_SET};

/// Amount in integer minor units (never floating point).
pub type MinorUnits = u64;
/// ISO 4217 alphabetic currency code.
pub type CurrencyCode = [u8; 3];
/// Counterparty identifier (BIC or LEI).
pub type PartyId = String;

/// A single institutional obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obligation {
    /// Deterministic obligation id (e.g. a UETR or a hash of the message).
    pub id: String,
    pub debtor: PartyId,
    pub creditor: PartyId,
    pub amount_minor: MinorUnits,
    pub currency: CurrencyCode,
}

/// A residual net delta to settle after cancellation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidualObligation {
    pub from: PartyId,
    pub to: PartyId,
    pub amount_minor: MinorUnits,
    pub currency: CurrencyCode,
    /// The original obligation ids this residual replaces (canonically sorted).
    pub references: Vec<String>,
}

/// The canonical output of a netting pass for one currency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NettingSet {
    pub currency: CurrencyCode,
    pub gross_minor: MinorUnits,
    pub net_minor: MinorUnits,
    pub cancelled_minor: MinorUnits,
    pub residuals: Vec<ResidualObligation>,
    pub digest: Hash32,
}

/// Netting failure. All variants reject the whole set (atomic).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NettingError {
    /// An amount of zero is not a valid obligation.
    ZeroAmount,
    /// Debtor and creditor are the same party.
    SelfObligation,
    /// An obligation is in a different currency than the netting set.
    CurrencyMismatch,
    /// Integer overflow in a sum.
    Overflow,
}

impl std::fmt::Display for NettingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroAmount => write!(f, "zero-amount obligation"),
            Self::SelfObligation => write!(f, "debtor equals creditor"),
            Self::CurrencyMismatch => write!(f, "currency mismatch"),
            Self::Overflow => write!(f, "integer overflow"),
        }
    }
}

impl std::error::Error for NettingError {}

fn obligation_canonical(o: &Obligation) -> Vec<u8> {
    let mut buf = Vec::new();
    put_len_prefixed(&mut buf, o.id.as_bytes());
    put_len_prefixed(&mut buf, o.debtor.as_bytes());
    put_len_prefixed(&mut buf, o.creditor.as_bytes());
    put_u64(&mut buf, o.amount_minor);
    buf.extend_from_slice(&o.currency);
    buf
}

fn residual_canonical(r: &ResidualObligation) -> Vec<u8> {
    let mut buf = Vec::new();
    put_len_prefixed(&mut buf, r.from.as_bytes());
    put_len_prefixed(&mut buf, r.to.as_bytes());
    put_u64(&mut buf, r.amount_minor);
    buf.extend_from_slice(&r.currency);
    put_u32(&mut buf, r.references.len() as u32);
    for reference in &r.references {
        put_len_prefixed(&mut buf, reference.as_bytes());
    }
    buf
}

/// Compute the netting digest over canonical sorted obligations and residuals.
pub fn netting_digest(
    currency: CurrencyCode,
    obligations: &[Obligation],
    residuals: &[ResidualObligation],
) -> Hash32 {
    let mut obs = obligations.to_vec();
    obs.sort_by(|a, b| {
        (&a.debtor, &a.creditor, a.amount_minor, &a.id).cmp(&(
            &b.debtor,
            &b.creditor,
            b.amount_minor,
            &b.id,
        ))
    });
    let mut res = residuals.to_vec();
    res.sort_by(|a, b| (&a.from, &a.to, a.amount_minor).cmp(&(&b.from, &b.to, b.amount_minor)));

    let mut buf = Vec::new();
    buf.extend_from_slice(TAG_NETTING_SET);
    buf.extend_from_slice(&currency);
    put_u32(&mut buf, obs.len() as u32);
    for o in &obs {
        buf.extend_from_slice(&obligation_canonical(o));
    }
    put_u32(&mut buf, res.len() as u32);
    for r in &res {
        buf.extend_from_slice(&residual_canonical(r));
    }
    hash_parts(&[&buf])
}

/// Compute the canonical netting set for one currency.
///
/// Procedure (deterministic):
/// 1. validate every obligation (non-zero, no self-obligation, same currency);
/// 2. sort by party; compute net positions with `i128` (checked);
/// 3. split into debtors and creditors (lexicographically sorted);
/// 4. greedily match residuals with two pointers.
pub fn net(currency: CurrencyCode, obligations: &[Obligation]) -> Result<NettingSet, NettingError> {
    let mut gross_minor: u64 = 0;
    for o in obligations {
        if o.amount_minor == 0 {
            return Err(NettingError::ZeroAmount);
        }
        if o.debtor == o.creditor {
            return Err(NettingError::SelfObligation);
        }
        if o.currency != currency {
            return Err(NettingError::CurrencyMismatch);
        }
        gross_minor = gross_minor
            .checked_add(o.amount_minor)
            .ok_or(NettingError::Overflow)?;
    }

    let mut net_positions: BTreeMap<PartyId, i128> = BTreeMap::new();
    for o in obligations {
        *net_positions.entry(o.creditor.clone()).or_default() += o.amount_minor as i128;
        *net_positions.entry(o.debtor.clone()).or_default() -= o.amount_minor as i128;
    }
    debug_assert_eq!(net_positions.values().sum::<i128>(), 0);

    let mut debtors: Vec<(PartyId, u64)> = net_positions
        .iter()
        .filter(|(_, v)| **v < 0)
        .map(|(k, v)| (k.clone(), (-*v) as u64))
        .collect();
    let mut creditors: Vec<(PartyId, u64)> = net_positions
        .iter()
        .filter(|(_, v)| **v > 0)
        .map(|(k, v)| (k.clone(), *v as u64))
        .collect();

    let mut residuals = Vec::new();
    let (mut di, mut ci) = (0usize, 0usize);
    while di < debtors.len() && ci < creditors.len() {
        let amount = debtors[di].1.min(creditors[ci].1);
        if amount > 0 {
            residuals.push(ResidualObligation {
                from: debtors[di].0.clone(),
                to: creditors[ci].0.clone(),
                amount_minor: amount,
                currency,
                references: Vec::new(),
            });
        }
        debtors[di].1 -= amount;
        creditors[ci].1 -= amount;
        if debtors[di].1 == 0 {
            di += 1;
        }
        if creditors[ci].1 == 0 {
            ci += 1;
        }
    }

    let net_minor: u64 = residuals.iter().fold(0u64, |acc, r| acc + r.amount_minor);
    let cancelled_minor = gross_minor - net_minor;
    let digest = netting_digest(currency, obligations, &residuals);

    Ok(NettingSet {
        currency,
        gross_minor,
        net_minor,
        cancelled_minor,
        residuals,
        digest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usd() -> CurrencyCode {
        *b"USD"
    }

    fn obl(id: &str, debtor: &str, creditor: &str, amount: u64) -> Obligation {
        Obligation {
            id: id.to_string(),
            debtor: debtor.to_string(),
            creditor: creditor.to_string(),
            amount_minor: amount,
            currency: usd(),
        }
    }

    #[test]
    fn bilateral_nets_to_delta() {
        let set = net(usd(), &[obl("1", "A", "B", 100), obl("2", "B", "A", 60)]).unwrap();
        assert_eq!(set.gross_minor, 160);
        assert_eq!(set.net_minor, 40);
        assert_eq!(set.cancelled_minor, 120);
        assert_eq!(
            set.residuals,
            vec![ResidualObligation {
                from: "A".into(),
                to: "B".into(),
                amount_minor: 40,
                currency: usd(),
                references: vec![],
            }]
        );
    }

    #[test]
    fn cycle_cancels_completely() {
        let set = net(
            usd(),
            &[
                obl("1", "A", "B", 100),
                obl("2", "B", "C", 100),
                obl("3", "C", "A", 100),
            ],
        )
        .unwrap();
        assert!(set.residuals.is_empty());
        assert_eq!(set.net_minor, 0);
        assert_eq!(set.cancelled_minor, 300);
    }

    #[test]
    fn chain_nets_through_intermediary() {
        let set = net(usd(), &[obl("1", "A", "B", 100), obl("2", "B", "C", 100)]).unwrap();
        // Net positions: A -100, B 0, C +100 -> A -> C 100.
        assert_eq!(set.residuals.len(), 1);
        assert_eq!(set.residuals[0].from, "A");
        assert_eq!(set.residuals[0].to, "C");
        assert_eq!(set.residuals[0].amount_minor, 100);
    }

    #[test]
    fn three_party_nets_to_two_residuals() {
        let set = net(
            usd(),
            &[
                obl("1", "A", "B", 100),
                obl("2", "B", "C", 50),
                obl("3", "C", "A", 25),
            ],
        )
        .unwrap();
        // Net positions: A -75, B +50, C +25 -> A->B 50, A->C 25.
        let mut res: Vec<(String, String, u64)> = set
            .residuals
            .iter()
            .map(|r| (r.from.clone(), r.to.clone(), r.amount_minor))
            .collect();
        res.sort();
        assert_eq!(
            res,
            vec![
                ("A".to_string(), "B".to_string(), 50),
                ("A".to_string(), "C".to_string(), 25),
            ]
        );
        assert_eq!(set.net_minor, 75);
    }

    #[test]
    fn order_invariance() {
        let a = net(
            usd(),
            &[
                obl("1", "A", "B", 100),
                obl("2", "B", "C", 50),
                obl("3", "C", "A", 25),
            ],
        )
        .unwrap();
        let b = net(
            usd(),
            &[
                obl("3", "C", "A", 25),
                obl("1", "A", "B", 100),
                obl("2", "B", "C", 50),
            ],
        )
        .unwrap();
        assert_eq!(a.digest, b.digest);
        assert_eq!(a.residuals, b.residuals);
    }

    #[test]
    fn rejects_zero_amount() {
        assert_eq!(
            net(usd(), &[obl("1", "A", "B", 0)]),
            Err(NettingError::ZeroAmount)
        );
    }

    #[test]
    fn rejects_self_obligation() {
        assert_eq!(
            net(usd(), &[obl("1", "A", "A", 10)]),
            Err(NettingError::SelfObligation)
        );
    }

    #[test]
    fn rejects_currency_mismatch() {
        let o = Obligation {
            id: "1".into(),
            debtor: "A".into(),
            creditor: "B".into(),
            amount_minor: 10,
            currency: *b"EUR",
        };
        assert_eq!(net(usd(), &[o]), Err(NettingError::CurrencyMismatch));
    }

    #[test]
    fn rejects_overflow() {
        let o = Obligation {
            id: "1".into(),
            debtor: "A".into(),
            creditor: "B".into(),
            amount_minor: u64::MAX,
            currency: usd(),
        };
        let o2 = Obligation {
            id: "2".into(),
            debtor: "B".into(),
            creditor: "C".into(),
            amount_minor: 1,
            currency: usd(),
        };
        assert_eq!(net(usd(), &[o, o2]), Err(NettingError::Overflow));
    }
}
