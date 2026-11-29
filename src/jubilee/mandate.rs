//! Deterministic mandate TTL for agentic commerce (x402/MCP) and sessions.
//!
//! Every mandate carries both a height and a unix expiry; effective expiry is
//! the earlier of the two, and equality is expired (hard TTL, no grace window).
//! Delegation may only narrow scope and shorten TTL.

/// Bitcoin anchor height (monotonic).
pub type Height = u64;
/// Unix seconds, evaluated via Bitcoin median-time-past (not local time).
pub type UnixSeconds = u64;

/// Maximum delegation depth.
pub const MAX_DELEGATION_DEPTH: u8 = 4;

/// The scope a mandate authorizes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MandateScope {
    X402Call {
        asset: String,
        max_amount_minor: u64,
        /// Empty = any payee.
        pay_to: Vec<String>,
    },
    McpTool {
        server: String,
        tool: String,
        /// `None` = any resource on the tool.
        resource: Option<String>,
    },
    Settlement {
        rails: Vec<String>,
        max_amount_minor: u64,
        /// Empty = any counterparty.
        counterparties: Vec<String>,
    },
}

/// A scoped, attenuable mandate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mandate {
    pub id: String,
    pub principal: String,
    pub subject: String,
    pub scope: MandateScope,
    pub issued_at: UnixSeconds,
    pub not_before: UnixSeconds,
    pub expires_at_unix: UnixSeconds,
    pub expires_at_height: Height,
    pub nonce: String,
    pub policy_id: String,
    pub parent: Option<String>,
    pub depth: u8,
}

/// Lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MandateState {
    Issued,
    Active,
    Expired,
    Revoked,
    Exhausted,
    Superseded,
}

/// Trusted clock for TTL evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MandateClock {
    pub height: Height,
    pub median_time_past: UnixSeconds,
}

/// TTL / delegation failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MandateError {
    /// Both expiry fields are mandatory and non-zero.
    Malformed,
    /// `now >= effective_expiry`.
    Expired,
    /// `now < not_before`.
    NotYetValid,
    /// A child outlives its parent.
    OutlivesParent,
    /// A child widens the parent's scope.
    WidensScope,
    /// Delegation exceeds the maximum depth or skips a level.
    TooDeep,
    /// The delegating principal differs from the parent principal.
    PrincipalMismatch,
}

impl std::fmt::Display for MandateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed => write!(f, "malformed mandate"),
            Self::Expired => write!(f, "mandate expired"),
            Self::NotYetValid => write!(f, "mandate not yet valid"),
            Self::OutlivesParent => write!(f, "delegation outlives parent"),
            Self::WidensScope => write!(f, "delegation widens scope"),
            Self::TooDeep => write!(f, "delegation too deep"),
            Self::PrincipalMismatch => write!(f, "principal mismatch"),
        }
    }
}

impl std::error::Error for MandateError {}

/// Strict TTL check. Equality with expiry is expired.
pub fn check_ttl(mandate: &Mandate, clock: &MandateClock) -> Result<(), MandateError> {
    if mandate.expires_at_height == 0 || mandate.expires_at_unix == 0 {
        return Err(MandateError::Malformed);
    }
    if clock.height >= mandate.expires_at_height
        || clock.median_time_past >= mandate.expires_at_unix
    {
        return Err(MandateError::Expired);
    }
    if clock.median_time_past < mandate.not_before {
        return Err(MandateError::NotYetValid);
    }
    Ok(())
}

fn vec_is_subset(child: &[String], parent: &[String]) -> bool {
    // Empty parent means "any".
    if parent.is_empty() {
        return true;
    }
    child.iter().all(|c| parent.contains(c))
}

/// Whether `child` is a subset of `parent` (different variants are never
/// comparable and therefore not a subset).
pub fn scope_is_subset(child: &MandateScope, parent: &MandateScope) -> bool {
    match (child, parent) {
        (
            MandateScope::X402Call {
                asset: ca,
                max_amount_minor: cm,
                pay_to: cp,
            },
            MandateScope::X402Call {
                asset: pa,
                max_amount_minor: pm,
                pay_to: pp,
            },
        ) => ca == pa && cm <= pm && vec_is_subset(cp, pp),
        (
            MandateScope::McpTool {
                server: cs,
                tool: ct,
                resource: cr,
            },
            MandateScope::McpTool {
                server: ps,
                tool: pt,
                resource: pr,
            },
        ) => {
            cs == ps
                && ct == pt
                && match (cr, pr) {
                    (Some(cr), Some(pr)) => cr == pr,
                    (_, None) => true,
                    (None, Some(_)) => false,
                }
        }
        (
            MandateScope::Settlement {
                rails: cr,
                max_amount_minor: cm,
                counterparties: cc,
            },
            MandateScope::Settlement {
                rails: pr,
                max_amount_minor: pm,
                counterparties: pc,
            },
        ) => vec_is_subset(cr, pr) && cm <= pm && vec_is_subset(cc, pc),
        _ => false,
    }
}

/// Validate a delegation (a child against its parent).
pub fn can_delegate(parent: &Mandate, child: &Mandate) -> Result<(), MandateError> {
    if child.expires_at_height > parent.expires_at_height
        || child.expires_at_unix > parent.expires_at_unix
    {
        return Err(MandateError::OutlivesParent);
    }
    if child.depth != parent.depth + 1 || child.depth > MAX_DELEGATION_DEPTH {
        return Err(MandateError::TooDeep);
    }
    if child.principal != parent.principal {
        return Err(MandateError::PrincipalMismatch);
    }
    if !scope_is_subset(&child.scope, &parent.scope) {
        return Err(MandateError::WidensScope);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Mandate {
        Mandate {
            id: "root".into(),
            principal: "alice".into(),
            subject: "agent-1".into(),
            scope: MandateScope::Settlement {
                rails: vec!["ISO20022".into(), "PAPSS".into()],
                max_amount_minor: 100_000,
                counterparties: vec!["BIC-A".into(), "BIC-B".into()],
            },
            issued_at: 1000,
            not_before: 1000,
            expires_at_unix: 10_000,
            expires_at_height: 900_000,
            nonce: "n1".into(),
            policy_id: "pol-1".into(),
            parent: None,
            depth: 0,
        }
    }

    fn clock(h: Height, mtp: UnixSeconds) -> MandateClock {
        MandateClock {
            height: h,
            median_time_past: mtp,
        }
    }

    #[test]
    fn one_before_expiry_is_valid() {
        let m = base();
        assert_eq!(check_ttl(&m, &clock(899_999, 9_999)), Ok(()));
    }

    #[test]
    fn equality_is_expired() {
        let m = base();
        assert_eq!(
            check_ttl(&m, &clock(900_000, 9_999)),
            Err(MandateError::Expired)
        );
        assert_eq!(
            check_ttl(&m, &clock(899_999, 10_000)),
            Err(MandateError::Expired)
        );
    }

    #[test]
    fn height_expires_first() {
        let m = base();
        assert_eq!(
            check_ttl(&m, &clock(900_000, 9_000)),
            Err(MandateError::Expired)
        );
    }

    #[test]
    fn time_expires_first() {
        let m = base();
        assert_eq!(
            check_ttl(&m, &clock(800_000, 10_000)),
            Err(MandateError::Expired)
        );
    }

    #[test]
    fn zero_expiry_is_malformed() {
        let mut m = base();
        m.expires_at_height = 0;
        assert_eq!(check_ttl(&m, &clock(1, 1)), Err(MandateError::Malformed));

        let mut m = base();
        m.expires_at_unix = 0;
        assert_eq!(check_ttl(&m, &clock(1, 1)), Err(MandateError::Malformed));
    }

    #[test]
    fn not_yet_valid() {
        let m = base();
        assert_eq!(
            check_ttl(&m, &clock(500_000, 999)),
            Err(MandateError::NotYetValid)
        );
    }

    #[test]
    fn child_cannot_outlive_parent() {
        let parent = base();
        let mut child = base();
        child.id = "child".into();
        child.depth = 1;
        child.parent = Some(parent.id.clone());
        child.expires_at_height = parent.expires_at_height + 1;
        assert_eq!(
            can_delegate(&parent, &child),
            Err(MandateError::OutlivesParent)
        );
    }

    #[test]
    fn child_cannot_widen_scope() {
        let parent = base();
        let mut child = base();
        child.id = "child".into();
        child.depth = 1;
        child.parent = Some(parent.id.clone());
        child.scope = MandateScope::Settlement {
            rails: vec!["ISO20022".into(), "PAPSS".into(), "SPFS".into()],
            max_amount_minor: 100_000,
            counterparties: vec!["BIC-A".into(), "BIC-B".into()],
        };
        assert_eq!(
            can_delegate(&parent, &child),
            Err(MandateError::WidensScope)
        );
    }

    #[test]
    fn child_cannot_skip_depth() {
        let parent = base();
        let mut child = base();
        child.id = "child".into();
        child.depth = 2; // skips level 1
        child.parent = Some(parent.id.clone());
        assert_eq!(can_delegate(&parent, &child), Err(MandateError::TooDeep));
    }

    #[test]
    fn valid_narrowing_delegation() {
        let parent = base();
        let mut child = base();
        child.id = "child".into();
        child.depth = 1;
        child.parent = Some(parent.id.clone());
        child.expires_at_height = parent.expires_at_height;
        child.expires_at_unix = parent.expires_at_unix - 1;
        child.scope = MandateScope::Settlement {
            rails: vec!["ISO20022".into()],
            max_amount_minor: 50_000,
            counterparties: vec!["BIC-A".into()],
        };
        assert_eq!(can_delegate(&parent, &child), Ok(()));
    }
}
