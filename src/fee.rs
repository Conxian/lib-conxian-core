//! Canonical settlement fee model (ADR-004).
//!
//! Single source of truth for the dynamic hybrid fee floor: a rail-specific
//! flat satoshi floor composed with a logarithmic 30-day volume decay and a
//! clamped system-load factor. Mirrors the `@conxian/market-sdk`
//! `calculateDynamicFee` reference so the Rust and TypeScript surfaces stay
//! aligned.

use serde::{Deserialize, Serialize};

use crate::control_model::TrustTier;

/// Settlement rails — the destination chains a settlement can settle on.
///
/// Distinct from the enclave-sdk *bridge* rails (Bisq/Boltz/Changelly/NTT/
/// Wormhole), which are cross-chain transport protocols. See ADR-004 §3.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettlementRail {
    Statechain,
    Sbtc,
    Rgb,
    Babylon,
    Fedimint,
    Lightning,
    /// Stacks DEX settlement (venue-neutral; formerly `AlexStacks`).
    StacksDex,
    EvmErc8183,
}

/// Logarithmic 30-day volume decay tiers (ADR-004 §3.2).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum VolumeDecayTier {
    /// 0.50% — launch / low volume.
    #[default]
    Tier1,
    /// 0.25%.
    Tier2,
    /// 0.15%.
    Tier3,
    /// 0.10% — high-velocity M2M.
    Tier4,
}

impl VolumeDecayTier {
    /// Raw basis-point rate for this tier (1 bps = 0.01%).
    pub const fn raw_basis_points(self) -> u32 {
        match self {
            Self::Tier1 => 50,
            Self::Tier2 => 25,
            Self::Tier3 => 15,
            Self::Tier4 => 10,
        }
    }

    /// Map a rolling 30-day settlement volume (sats) to a decay tier.
    pub fn from_monthly_volume(volume_sat: u64) -> Self {
        if volume_sat < TIER2_MIN_MONTHLY_SATS {
            Self::Tier1
        } else if volume_sat < TIER3_MIN_MONTHLY_SATS {
            Self::Tier2
        } else if volume_sat < TIER4_MIN_MONTHLY_SATS {
            Self::Tier3
        } else {
            Self::Tier4
        }
    }

    /// Suggest a tier with hysteresis (ADR-004 §4.2).
    ///
    /// Moves at most one tier per call and only once the volume has cleared a
    /// boundary by [`TIER_HYSTERESIS_BPS`], so a client oscillating near a
    /// threshold does not thrash between rates. Repeated calls converge to the
    /// raw tier.
    pub fn suggest_with_hysteresis(volume_sat: u64, current: Self) -> Self {
        let raw = Self::from_monthly_volume(volume_sat);
        if raw == current {
            return current;
        }
        if raw > current {
            let next = current.next();
            let band = next.lower_bound() + next.lower_bound() * TIER_HYSTERESIS_BPS / 10_000;
            if volume_sat >= band {
                next
            } else {
                current
            }
        } else {
            let band = current.lower_bound() - current.lower_bound() * TIER_HYSTERESIS_BPS / 10_000;
            if volume_sat <= band {
                current.prev()
            } else {
                current
            }
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Tier1 => Self::Tier2,
            Self::Tier2 => Self::Tier3,
            Self::Tier3 | Self::Tier4 => Self::Tier4,
        }
    }

    fn prev(self) -> Self {
        match self {
            Self::Tier1 | Self::Tier2 => Self::Tier1,
            Self::Tier3 => Self::Tier2,
            Self::Tier4 => Self::Tier3,
        }
    }

    fn lower_bound(self) -> u64 {
        match self {
            Self::Tier1 => 0,
            Self::Tier2 => TIER2_MIN_MONTHLY_SATS,
            Self::Tier3 => TIER3_MIN_MONTHLY_SATS,
            Self::Tier4 => TIER4_MIN_MONTHLY_SATS,
        }
    }
}

/// Minimum percentage floor (bps) the decayed rate can never fall below.
pub const MIN_PERCENTAGE_FLOOR_BPS: u32 = 10;

/// System-load factor bounds (ADR-004 §3.3).
pub const SYSTEM_LOAD_FACTOR_MIN: f64 = 1.0;
pub const SYSTEM_LOAD_FACTOR_MAX: f64 = 3.0;

/// Map a mempool fee percentile (0–100) to a system-load factor (1.0–3.0).
///
/// Below the 50th percentile there is no congestion surcharge; the factor rises
/// linearly to 2.0 at the 90th percentile and 3.0 at the 100th percentile
/// (ADR-004 §3.3). A caller wires a live mempool feed here; until then it
/// falls back to [`StaticLoadOracle`].
pub fn load_factor_from_mempool_percentile(percentile: f64) -> f64 {
    let p = percentile.clamp(0.0, 100.0);
    if p < 50.0 {
        1.0
    } else if p < 90.0 {
        1.0 + (p - 50.0) / 40.0
    } else {
        2.0 + (p - 90.0) / 10.0
    }
}

/// Monthly settlement-volume thresholds (sats) between decay tiers (ADR-004 §4.2).
pub const TIER2_MIN_MONTHLY_SATS: u64 = 10_000_000; // ~0.1 BTC
pub const TIER3_MIN_MONTHLY_SATS: u64 = 100_000_000; // ~1 BTC
pub const TIER4_MIN_MONTHLY_SATS: u64 = 1_000_000_000; // ~10 BTC

/// Hysteresis band (bps) around tier boundaries to prevent rate thrashing.
pub const TIER_HYSTERESIS_BPS: u64 = 500; // 5%

/// Source of the system-load factor (ADR-004 §3.3).
///
/// Wire a mempool/oracle feed behind this trait; fall back to
/// [`StaticLoadOracle`] when a live source is unavailable.
pub trait LoadOracle: Send + Sync {
    fn load_factor(&self) -> f64;
}

/// A static (no-congestion) load oracle.
#[derive(Debug, Clone, Copy)]
pub struct StaticLoadOracle {
    pub factor: f64,
}

impl LoadOracle for StaticLoadOracle {
    fn load_factor(&self) -> f64 {
        self.factor
    }
}

/// Margin over measured rail cost that sets the flat floor (interchange-plus).
pub const RAIL_FLOOR_MARGIN_BPS: u64 = 2500; // +25%

/// Per-rail settlement cost estimate (sats) — recalibrated by ADR-005 from
/// researched costs; replace with measured cost when per-rail telemetry lands
/// (G8 calibration). See `docs/FEE_MODEL_BENCHMARK.md`.
pub fn rail_cost_estimate(rail: SettlementRail) -> u64 {
    match rail {
        SettlementRail::Lightning => 8,    // ~1–2 sat median routing
        SettlementRail::Statechain => 100, // flat 100 sat VTXO transfer
        SettlementRail::Fedimint => 20,    // e-cash, near-zero transfer
        SettlementRail::Rgb => 250,        // Bitcoin OP_RETURN anchor
        SettlementRail::Sbtc => 300,       // Bitcoin L1 peg + Stacks tx
        SettlementRail::StacksDex => 40,   // Stacks DEX settlement tx ~sub-cent
        SettlementRail::Babylon => 40,     // Cosmos tx ~sub-cent
        SettlementRail::EvmErc8183 => 60,  // L2 gas + L1 data (Base/Arb/Opt)
    }
}

/// Derive a flat floor from cost + margin: `cost × (1 + margin_bps / 10_000)`.
pub fn rail_floor_from_cost(cost_sat: u64, margin_bps: u64) -> u64 {
    cost_sat * (10_000 + margin_bps) / 10_000
}

/// Rail-specific flat satoshi floors (ADR-004 §3.1).
///
/// Lightning `base_fee` analog: prices the fixed overhead of settling on a
/// rail (interchange-plus = cost + margin), independent of the settled amount.
/// Derived from [`rail_cost_estimate`] and [`RAIL_FLOOR_MARGIN_BPS`].
pub fn rail_default_flat_floor(rail: SettlementRail) -> u64 {
    rail_floor_from_cost(rail_cost_estimate(rail), RAIL_FLOOR_MARGIN_BPS)
}

/// Decayed basis-point rate for a volume tier, never below the percentage floor.
pub fn volume_decayed_bps(tier: VolumeDecayTier) -> u32 {
    tier.raw_basis_points().max(MIN_PERCENTAGE_FLOOR_BPS)
}

/// Fee distribution targets (50/30/20) — ADR-004 §3.4.
pub const FEE_DISTRIBUTION_OPS_BPS: u64 = 50;
pub const FEE_DISTRIBUTION_FOUNDERS_BPS: u64 = 30;

/// 50/30/20 fee distribution split.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeeDistribution {
    pub operations_sat: u64,
    pub founders_sat: u64,
    pub ecosystem_sat: u64,
}

/// Inputs to [`calculate_dynamic_fee`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeeOptions {
    pub trust_tier: TrustTier,
    pub rail: SettlementRail,
    pub amount_sat: u64,
    #[serde(default)]
    pub volume_decay_tier: VolumeDecayTier,
    #[serde(default = "default_system_load_factor")]
    pub system_load_factor: f64,
    /// When true, the percentage component is replaced by the flat floor — the
    /// subscription/committed-use pricing link to nexus
    /// `SubscriptionTier::Enterprise` (G5). See `docs/FEE_MODEL_BENCHMARK.md`.
    #[serde(default)]
    pub enterprise_subscription_cap: bool,
}

/// Default system-load factor (no congestion).
pub const fn default_system_load_factor() -> f64 {
    1.0
}

/// Result of a dynamic fee calculation (ADR-004 §3.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DynamicFeeResult {
    pub trust_tier: TrustTier,
    pub rail: SettlementRail,
    pub amount_sat: u64,
    pub percentage_fee_sat: u64,
    pub flat_floor_sat: u64,
    pub effective_fee_sat: u64,
    pub effective_bps: u32,
    pub system_load_factor: f64,
    pub volume_decay_tier: VolumeDecayTier,
    pub distribution: FeeDistribution,
}

/// Error returned when a fee calculation is rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeeError {
    /// Settlement is disabled for the observer-only trust tier.
    ObserverOnlyTier,
}

impl std::fmt::Display for FeeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ObserverOnlyTier => write!(f, "settlement disabled for ObserverOnly tier"),
        }
    }
}

impl std::error::Error for FeeError {}

/// Calculate a dynamic settlement fee (ADR-004).
///
/// `effective_fee_sat = max(percentage_fee_sat, flat_floor_sat) * load_factor`,
/// where `percentage_fee_sat = amount_sat * decayed_bps / 10_000`. The
/// enterprise subscription cap replaces the percentage component with the flat
/// floor. The load factor is clamped to `[1.0, 3.0]` and quantised to two
/// decimal places before scaling, matching the TypeScript reference.
pub fn calculate_dynamic_fee(options: FeeOptions) -> Result<DynamicFeeResult, FeeError> {
    if options.trust_tier == TrustTier::ObserverOnly {
        return Err(FeeError::ObserverOnlyTier);
    }

    let load_factor = options
        .system_load_factor
        .clamp(SYSTEM_LOAD_FACTOR_MIN, SYSTEM_LOAD_FACTOR_MAX);
    let decay_bps = volume_decayed_bps(options.volume_decay_tier);
    let flat_floor = rail_default_flat_floor(options.rail);

    let percentage_fee_sat = (options.amount_sat as u128 * decay_bps as u128 / 10_000) as u64;

    let base_fee_sat = if options.enterprise_subscription_cap {
        flat_floor
    } else {
        percentage_fee_sat.max(flat_floor)
    };

    // Quantise the load factor to 2 decimal places before scaling (mirrors the
    // TypeScript `BigInt(Math.round(loadFactor * 100)) / 100n`).
    let load_scale = (load_factor * 100.0).round() as u128;
    let effective_fee_sat = (base_fee_sat as u128 * load_scale / 100) as u64;

    let operations_sat = effective_fee_sat * FEE_DISTRIBUTION_OPS_BPS / 100;
    let founders_sat = effective_fee_sat * FEE_DISTRIBUTION_FOUNDERS_BPS / 100;
    let ecosystem_sat = effective_fee_sat - operations_sat - founders_sat;

    let effective_bps = if options.amount_sat == 0 {
        decay_bps
    } else {
        ((effective_fee_sat as u128 * 10_000) / options.amount_sat as u128) as u32
    };

    Ok(DynamicFeeResult {
        trust_tier: options.trust_tier,
        rail: options.rail,
        amount_sat: options.amount_sat,
        percentage_fee_sat,
        flat_floor_sat: flat_floor,
        effective_fee_sat,
        effective_bps,
        system_load_factor: load_factor,
        volume_decay_tier: options.volume_decay_tier,
        distribution: FeeDistribution {
            operations_sat,
            founders_sat,
            ecosystem_sat,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(rail: SettlementRail, amount_sat: u64) -> FeeOptions {
        FeeOptions {
            trust_tier: TrustTier::Strict,
            rail,
            amount_sat,
            volume_decay_tier: VolumeDecayTier::Tier1,
            system_load_factor: 1.0,
            enterprise_subscription_cap: false,
        }
    }

    #[test]
    fn rail_floors_are_ordered() {
        assert_eq!(rail_default_flat_floor(SettlementRail::Lightning), 10);
        assert_eq!(rail_default_flat_floor(SettlementRail::Fedimint), 25);
        assert_eq!(rail_default_flat_floor(SettlementRail::StacksDex), 50);
        assert_eq!(rail_default_flat_floor(SettlementRail::Babylon), 50);
        assert_eq!(rail_default_flat_floor(SettlementRail::EvmErc8183), 75);
        assert_eq!(rail_default_flat_floor(SettlementRail::Statechain), 125);
        assert_eq!(rail_default_flat_floor(SettlementRail::Rgb), 312);
        assert_eq!(rail_default_flat_floor(SettlementRail::Sbtc), 375);
    }

    #[test]
    fn stacks_dex_wire_name_is_debranded() {
        assert_eq!(
            serde_json::to_string(&SettlementRail::StacksDex).unwrap(),
            "\"stacks_dex\""
        );
        assert!(serde_json::from_str::<SettlementRail>("\"alex_stacks\"").is_err());
    }

    #[test]
    fn rail_floor_is_cost_plus_margin() {
        // cost × (1 + 25%).
        assert_eq!(rail_floor_from_cost(8, RAIL_FLOOR_MARGIN_BPS), 10);
        assert_eq!(rail_floor_from_cost(60, RAIL_FLOOR_MARGIN_BPS), 75);
        // A zero-margin floor equals cost.
        assert_eq!(rail_floor_from_cost(8, 0), 8);
        // The default floor is the cost model with the default margin.
        assert_eq!(
            rail_default_flat_floor(SettlementRail::Lightning),
            rail_floor_from_cost(
                rail_cost_estimate(SettlementRail::Lightning),
                RAIL_FLOOR_MARGIN_BPS
            )
        );
    }

    #[test]
    fn load_factor_from_mempool_percentile_monotonic() {
        assert_eq!(load_factor_from_mempool_percentile(0.0), 1.0);
        assert_eq!(load_factor_from_mempool_percentile(49.0), 1.0);
        assert_eq!(load_factor_from_mempool_percentile(50.0), 1.0);
        assert!((load_factor_from_mempool_percentile(70.0) - 1.5).abs() < 1e-9);
        assert!((load_factor_from_mempool_percentile(90.0) - 2.0).abs() < 1e-9);
        assert!((load_factor_from_mempool_percentile(95.0) - 2.5).abs() < 1e-9);
        assert_eq!(load_factor_from_mempool_percentile(100.0), 3.0);
        // Clamped outside [0, 100].
        assert_eq!(load_factor_from_mempool_percentile(-5.0), 1.0);
        assert_eq!(load_factor_from_mempool_percentile(150.0), 3.0);
    }

    #[test]
    fn volume_decay_tiers() {
        assert_eq!(volume_decayed_bps(VolumeDecayTier::Tier1), 50);
        assert_eq!(volume_decayed_bps(VolumeDecayTier::Tier2), 25);
        assert_eq!(volume_decayed_bps(VolumeDecayTier::Tier3), 15);
        assert_eq!(volume_decayed_bps(VolumeDecayTier::Tier4), 10);
    }

    #[test]
    fn volume_to_tier_mapping() {
        assert_eq!(
            VolumeDecayTier::from_monthly_volume(0),
            VolumeDecayTier::Tier1
        );
        assert_eq!(
            VolumeDecayTier::from_monthly_volume(9_999_999),
            VolumeDecayTier::Tier1
        );
        assert_eq!(
            VolumeDecayTier::from_monthly_volume(10_000_000),
            VolumeDecayTier::Tier2
        );
        assert_eq!(
            VolumeDecayTier::from_monthly_volume(100_000_000),
            VolumeDecayTier::Tier3
        );
        assert_eq!(
            VolumeDecayTier::from_monthly_volume(1_000_000_000),
            VolumeDecayTier::Tier4
        );
    }

    #[test]
    fn hysteresis_prevents_thrashing() {
        // Above the Tier2 boundary (10M) but below the +5% band (10.5M): stay.
        assert_eq!(
            VolumeDecayTier::suggest_with_hysteresis(10_200_000, VolumeDecayTier::Tier1),
            VolumeDecayTier::Tier1
        );
        // Above the band: upgrade.
        assert_eq!(
            VolumeDecayTier::suggest_with_hysteresis(10_600_000, VolumeDecayTier::Tier1),
            VolumeDecayTier::Tier2
        );
        // Below the Tier2 boundary (10M) but above the -5% band (9.5M): stay.
        assert_eq!(
            VolumeDecayTier::suggest_with_hysteresis(9_700_000, VolumeDecayTier::Tier2),
            VolumeDecayTier::Tier2
        );
        // Below the band: downgrade.
        assert_eq!(
            VolumeDecayTier::suggest_with_hysteresis(9_400_000, VolumeDecayTier::Tier2),
            VolumeDecayTier::Tier1
        );
    }

    #[test]
    fn hysteresis_moves_one_tier_at_a_time() {
        let v = 2_000_000_000;
        let t1 = VolumeDecayTier::suggest_with_hysteresis(v, VolumeDecayTier::Tier1);
        assert_eq!(t1, VolumeDecayTier::Tier2);
        let t2 = VolumeDecayTier::suggest_with_hysteresis(v, t1);
        assert_eq!(t2, VolumeDecayTier::Tier3);
        let t3 = VolumeDecayTier::suggest_with_hysteresis(v, t2);
        assert_eq!(t3, VolumeDecayTier::Tier4);
    }

    #[test]
    fn micro_payment_hits_flat_floor() {
        // 5 sat Lightning settlement: percentage is 0 sat, floor is 10 sat.
        let r = calculate_dynamic_fee(opts(SettlementRail::Lightning, 5)).unwrap();
        assert_eq!(r.percentage_fee_sat, 0);
        assert_eq!(r.effective_fee_sat, 10);
        assert_eq!(r.effective_bps, 20_000);
    }

    #[test]
    fn percentage_dominates_large_settlement() {
        // 1_000_000 sat Tier1 (50 bps) = 5_000 sat percentage.
        let r = calculate_dynamic_fee(opts(SettlementRail::Lightning, 1_000_000)).unwrap();
        assert_eq!(r.percentage_fee_sat, 5_000);
        assert_eq!(r.effective_fee_sat, 5_000);
        assert_eq!(r.effective_bps, 50);
    }

    #[test]
    fn enterprise_cap_uses_flat_floor() {
        let mut o = opts(SettlementRail::Sbtc, 1_000_000);
        o.enterprise_subscription_cap = true;
        let r = calculate_dynamic_fee(o).unwrap();
        assert_eq!(r.effective_fee_sat, 375);
    }

    #[test]
    fn load_factor_clamped_and_quantised() {
        let mut o = opts(SettlementRail::Lightning, 5);
        o.system_load_factor = 2.5;
        // base 10 * round(2.5*100)/100 = 25.
        assert_eq!(calculate_dynamic_fee(o).unwrap().effective_fee_sat, 25);

        let mut o = opts(SettlementRail::Lightning, 5);
        o.system_load_factor = 5.0; // clamped to 3.0
        assert_eq!(calculate_dynamic_fee(o).unwrap().effective_fee_sat, 30);
    }

    #[test]
    fn observer_only_rejected() {
        let mut o = opts(SettlementRail::Lightning, 100);
        o.trust_tier = TrustTier::ObserverOnly;
        assert_eq!(calculate_dynamic_fee(o), Err(FeeError::ObserverOnlyTier));
    }

    #[test]
    fn distribution_conserves_total() {
        let r = calculate_dynamic_fee(opts(SettlementRail::Babylon, 123_456)).unwrap();
        let d = r.distribution;
        assert_eq!(
            d.operations_sat + d.founders_sat + d.ecosystem_sat,
            r.effective_fee_sat
        );
        // 50/30/20 of 617 sat (50 bps on 123_456 = 617 sat, Babylon floor 50 → 617).
        assert_eq!(d.operations_sat, r.effective_fee_sat * 50 / 100);
        assert_eq!(d.founders_sat, r.effective_fee_sat * 30 / 100);
    }

    #[derive(serde::Deserialize)]
    struct ConformanceFixture {
        #[allow(dead_code)]
        schema_version: u32,
        #[allow(dead_code)]
        description: String,
        cases: Vec<ConformanceCase>,
    }

    #[derive(serde::Deserialize)]
    struct ConformanceCase {
        id: String,
        trust_tier: TrustTier,
        rail: SettlementRail,
        amount_sat: u64,
        #[serde(default)]
        volume_decay_tier: VolumeDecayTier,
        #[serde(default = "default_system_load_factor")]
        system_load_factor: f64,
        #[serde(default)]
        enterprise_subscription_cap: bool,
        expected: ConformanceExpected,
    }

    #[derive(serde::Deserialize)]
    struct ConformanceExpected {
        percentage_fee_sat: u64,
        flat_floor_sat: u64,
        effective_fee_sat: u64,
        effective_bps: u32,
        distribution: FeeDistribution,
    }

    #[test]
    fn fee_conformance_vectors() {
        let fixture: ConformanceFixture =
            serde_json::from_str(include_str!("../fixtures/fee_conformance.json"))
                .expect("conformance fixture must parse");

        for case in fixture.cases {
            let result = calculate_dynamic_fee(FeeOptions {
                trust_tier: case.trust_tier,
                rail: case.rail,
                amount_sat: case.amount_sat,
                volume_decay_tier: case.volume_decay_tier,
                system_load_factor: case.system_load_factor,
                enterprise_subscription_cap: case.enterprise_subscription_cap,
            })
            .unwrap_or_else(|e| panic!("case {} rejected: {e}", case.id));

            assert_eq!(
                result.percentage_fee_sat, case.expected.percentage_fee_sat,
                "case {} percentage_fee_sat",
                case.id
            );
            assert_eq!(
                result.flat_floor_sat, case.expected.flat_floor_sat,
                "case {} flat_floor_sat",
                case.id
            );
            assert_eq!(
                result.effective_fee_sat, case.expected.effective_fee_sat,
                "case {} effective_fee_sat",
                case.id
            );
            assert_eq!(
                result.effective_bps, case.expected.effective_bps,
                "case {} effective_bps",
                case.id
            );
            assert_eq!(
                result.distribution, case.expected.distribution,
                "case {} distribution",
                case.id
            );
        }
    }
}
