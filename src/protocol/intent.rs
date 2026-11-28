//! ERC-7683: Cross-Chain Intent Standard
//! Solver selection and bidding logic

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const FDC3_INSTRUMENT_CONTEXT_TYPE: &str = "fdc3.instrument";
pub const FDC3_PAYMENT_CONTEXT_TYPE: &str = "fdc3.payment";
pub const FDC3_TRANSACTION_RESULT_CONTEXT_TYPE: &str = "fdc3.transactionResult";
const MAX_FDC3_FIELD_BYTES: usize = 512;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Solver {
    pub id: String,
    pub address: String,
    pub reputation_score: u32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Bid {
    pub solver_id: String,
    pub amount_sats: u64,
    pub estimated_latency_blocks: u32,
    pub fee_sats: u64,
}

/// FDC3 3.0 instrument context.
///
/// FDC3 only requires at least one identifier. `ticker`, `isin` and `id` are
/// standard identifier surfaces; `conxian_asset_id` is an optional Conxian
/// extension and must never be required for interoperability.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct Fdc3Instrument {
    #[serde(rename = "type", default = "default_instrument_context_type")]
    pub context_type: String,
    #[serde(default)]
    pub ticker: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub isin: Option<String>,
    #[serde(default)]
    pub conxian_asset_id: String,
    /// Standard FDC3 identifiers keyed by scheme (e.g. `ISIN`, `FIGI`, `RIC`).
    #[serde(default)]
    pub id: HashMap<String, String>,
}

/// Party in an FDC3 `fdc3.payment` context.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, Default)]
pub struct Fdc3Party {
    #[serde(default)]
    pub name: Option<String>,
    pub account: String,
    #[serde(default)]
    pub agent: Option<String>,
}

/// FDC3 3.0 `fdc3.payment` context (ISO 20022 `pacs.008`-aligned).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Fdc3Payment {
    #[serde(rename = "type", default = "default_payment_context_type")]
    pub context_type: String,
    pub id: HashMap<String, String>,
    #[serde(default)]
    pub name: Option<String>,
    pub amount: f64,
    pub currency: String,
    pub debtor: Fdc3Party,
    pub creditor: Fdc3Party,
    #[serde(default, rename = "networkRouting")]
    pub network_routing: Option<HashMap<String, String>>,
}

fn default_instrument_context_type() -> String {
    FDC3_INSTRUMENT_CONTEXT_TYPE.to_string()
}

fn default_payment_context_type() -> String {
    FDC3_PAYMENT_CONTEXT_TYPE.to_string()
}

impl Default for Fdc3Instrument {
    fn default() -> Self {
        Self {
            context_type: FDC3_INSTRUMENT_CONTEXT_TYPE.to_string(),
            ticker: String::new(),
            name: None,
            isin: None,
            conxian_asset_id: String::new(),
            id: HashMap::new(),
        }
    }
}

/// Status values defined by FDC3 `fdc3.transactionResult`.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Fdc3TransactionStatus {
    Created,
    Deleted,
    Updated,
    Failed,
}

/// FDC3 3.0 `fdc3.transactionResult` context.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Fdc3TransactionResult {
    #[serde(rename = "type", default = "default_transaction_result_context_type")]
    pub context_type: String,
    pub status: Fdc3TransactionStatus,
    #[serde(default)]
    pub context: Option<serde_json::Value>,
    #[serde(default)]
    pub message: Option<String>,
}

fn default_transaction_result_context_type() -> String {
    FDC3_TRANSACTION_RESULT_CONTEXT_TYPE.to_string()
}

/// Typed errors for intent handling and FDC3 resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntentError {
    /// The FDC3 instrument is missing a standard identifier or contains invalid fields.
    InvalidFdc3Instrument(String),
    /// The FDC3 payment context is missing or contains invalid fields.
    InvalidFdc3Payment(String),
    /// The FDC3 transaction result context is invalid.
    InvalidFdc3TransactionResult(String),
    /// A solver bid contains invalid parameters (empty ID, zero amount, fee exceeding amount, zero blocks).
    InvalidBid(String),
    /// Requested intent amount is zero or invalid.
    InvalidAmount(u64),
    /// Destination address or payload is empty or whitespace.
    InvalidDestination(String),
    /// Solver ID is empty or whitespace.
    EmptySolverId,
}

impl std::fmt::Display for IntentError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::InvalidFdc3Instrument(reason) => write!(f, "invalid FDC3 instrument: {reason}"),
            Self::InvalidFdc3Payment(reason) => write!(f, "invalid FDC3 payment: {reason}"),
            Self::InvalidFdc3TransactionResult(reason) => {
                write!(f, "invalid FDC3 transaction result: {reason}")
            }
            Self::InvalidBid(reason) => write!(f, "invalid bid parameters: {reason}"),
            Self::InvalidAmount(amt) => write!(f, "invalid intent amount: {amt} (must be > 0)"),
            Self::InvalidDestination(reason) => write!(f, "invalid intent destination: {reason}"),
            Self::EmptySolverId => write!(f, "solver ID cannot be empty or whitespace"),
        }
    }
}

impl std::error::Error for IntentError {}

impl Bid {
    /// Validates bid parameters according to fail-closed protocol invariants.
    pub fn validate(&self) -> Result<(), IntentError> {
        if self.solver_id.trim().is_empty() {
            return Err(IntentError::EmptySolverId);
        }
        if self.amount_sats == 0 {
            return Err(IntentError::InvalidBid(
                "amount_sats must be greater than zero".to_string(),
            ));
        }
        if self.estimated_latency_blocks == 0 {
            return Err(IntentError::InvalidBid(
                "estimated_latency_blocks must be at least 1".to_string(),
            ));
        }
        if self.fee_sats > self.amount_sats {
            return Err(IntentError::InvalidBid(format!(
                "fee_sats ({}) cannot exceed amount_sats ({})",
                self.fee_sats, self.amount_sats
            )));
        }
        Ok(())
    }
}

impl Fdc3Instrument {
    /// Validates that the context carries at least one standard FDC3 identifier.
    ///
    /// `conxian_asset_id` is deliberately not sufficient on its own: a foreign
    /// FDC3 application cannot be expected to know a Conxian-internal identifier.
    pub fn validate(&self) -> Result<(), IntentError> {
        if self.context_type != FDC3_INSTRUMENT_CONTEXT_TYPE {
            return Err(IntentError::InvalidFdc3Instrument(format!(
                "type must be {FDC3_INSTRUMENT_CONTEXT_TYPE}"
            )));
        }
        validate_optional_fdc3_text("instrument ticker", Some(self.ticker.as_str()))
            .map_err(IntentError::InvalidFdc3Instrument)?;
        validate_optional_fdc3_text("instrument name", self.name.as_deref())
            .map_err(IntentError::InvalidFdc3Instrument)?;
        validate_optional_fdc3_text("instrument ISIN", self.isin.as_deref())
            .map_err(IntentError::InvalidFdc3Instrument)?;
        validate_optional_fdc3_text("Conxian asset id", Some(self.conxian_asset_id.as_str()))
            .map_err(IntentError::InvalidFdc3Instrument)?;
        validate_fdc3_id_map("instrument id", &self.id)
            .map_err(IntentError::InvalidFdc3Instrument)?;

        let has_ticker = !self.ticker.trim().is_empty();
        let has_isin = self
            .isin
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty());
        let has_id_map = self
            .id
            .iter()
            .any(|(key, value)| !key.trim().is_empty() && !value.trim().is_empty());

        if !(has_ticker || has_isin || has_id_map) {
            return Err(IntentError::InvalidFdc3Instrument(
                "at least one standard identifier (ticker, ISIN, or id map) is required"
                    .to_string(),
            ));
        }
        Ok(())
    }

    /// Serializes the context using the FDC3 JSON wire shape.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Parses an FDC3 JSON context.
    pub fn from_json(value: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(value)
    }
}

impl Fdc3Payment {
    /// Validates the `fdc3.payment` fields needed for ISO 20022 routing.
    pub fn validate(&self) -> Result<(), IntentError> {
        if self.context_type != FDC3_PAYMENT_CONTEXT_TYPE {
            return Err(IntentError::InvalidFdc3Payment(format!(
                "type must be {FDC3_PAYMENT_CONTEXT_TYPE}"
            )));
        }
        if !self.amount.is_finite() || self.amount <= 0.0 {
            return Err(IntentError::InvalidFdc3Payment(
                "amount must be a finite positive number".to_string(),
            ));
        }
        if self.currency.len() != 3 || !self.currency.bytes().all(|byte| byte.is_ascii_uppercase())
        {
            return Err(IntentError::InvalidFdc3Payment(
                "currency must be a three-letter uppercase ISO 4217 code".to_string(),
            ));
        }
        validate_optional_fdc3_text("payment name", self.name.as_deref())
            .map_err(IntentError::InvalidFdc3Payment)?;
        validate_fdc3_id_map("payment id", &self.id).map_err(IntentError::InvalidFdc3Payment)?;
        if !self
            .id
            .iter()
            .any(|(key, value)| !key.trim().is_empty() && !value.trim().is_empty())
        {
            return Err(IntentError::InvalidFdc3Payment(
                "at least one payment identifier (for example UETR) is required".to_string(),
            ));
        }
        validate_fdc3_party("debtor", &self.debtor).map_err(IntentError::InvalidFdc3Payment)?;
        validate_fdc3_party("creditor", &self.creditor).map_err(IntentError::InvalidFdc3Payment)?;
        if let Some(routing) = &self.network_routing {
            validate_fdc3_id_map("networkRouting", routing)
                .map_err(IntentError::InvalidFdc3Payment)?;
        }
        Ok(())
    }

    /// Serializes the context using the FDC3 JSON wire shape.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Parses an FDC3 JSON context.
    pub fn from_json(value: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(value)
    }
}

impl Fdc3TransactionResult {
    /// Validates the FDC3 `fdc3.transactionResult` envelope.
    pub fn validate(&self) -> Result<(), IntentError> {
        if self.context_type != FDC3_TRANSACTION_RESULT_CONTEXT_TYPE {
            return Err(IntentError::InvalidFdc3TransactionResult(format!(
                "type must be {FDC3_TRANSACTION_RESULT_CONTEXT_TYPE}"
            )));
        }
        validate_optional_fdc3_text("transaction result message", self.message.as_deref())
            .map_err(IntentError::InvalidFdc3TransactionResult)?;
        Ok(())
    }

    /// Serializes the context using the FDC3 JSON wire shape.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Parses an FDC3 JSON context.
    pub fn from_json(value: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(value)
    }
}

fn validate_fdc3_party(label: &str, party: &Fdc3Party) -> Result<(), String> {
    if party.account.trim().is_empty() {
        return Err(format!("{label}.account cannot be empty or whitespace"));
    }
    validate_optional_fdc3_text(&format!("{label}.name"), party.name.as_deref())?;
    validate_optional_fdc3_text(&format!("{label}.account"), Some(party.account.as_str()))?;
    validate_optional_fdc3_text(&format!("{label}.agent"), party.agent.as_deref())?;
    Ok(())
}

fn validate_fdc3_id_map(label: &str, identifiers: &HashMap<String, String>) -> Result<(), String> {
    for (key, value) in identifiers {
        if key.trim().is_empty() {
            return Err(format!("{label} contains an empty key"));
        }
        validate_optional_fdc3_text(&format!("{label}.{key}"), Some(key.as_str()))?;
        validate_optional_fdc3_text(&format!("{label}.{key} value"), Some(value.as_str()))?;
    }
    Ok(())
}

fn validate_optional_fdc3_text(label: &str, value: Option<&str>) -> Result<(), String> {
    let Some(value) = value else {
        return Ok(());
    };
    if value.len() > MAX_FDC3_FIELD_BYTES || value.chars().any(char::is_control) {
        return Err(format!(
            "{label} is invalid or exceeds {MAX_FDC3_FIELD_BYTES} bytes"
        ));
    }
    Ok(())
}

pub struct IntentManager;

impl IntentManager {
    /// Ranks bids based on yield, cost, and latency
    /// Score = (Amount * 0.4) - (Fee * 0.2) - (Latency * 0.4)
    pub fn rank_bids(bids: &[Bid]) -> Vec<Bid> {
        let mut sorted_bids = bids.to_vec();
        sorted_bids.sort_by(|a, b| {
            // Normalize latency to sats-equivalent impact for ranking
            // 1 block of latency is worth ~50,000 sats in this model
            let score_a = (a.amount_sats as f64 * 0.4)
                - (a.fee_sats as f64 * 0.2)
                - (a.estimated_latency_blocks as f64 * 50_000.0 * 0.4);
            let score_b = (b.amount_sats as f64 * 0.4)
                - (b.fee_sats as f64 * 0.2)
                - (b.estimated_latency_blocks as f64 * 50_000.0 * 0.4);
            score_b
                .partial_cmp(&score_a)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        sorted_bids
    }

    /// Ranks bids with fail-closed validation of each bid parameter.
    pub fn rank_bids_checked(bids: &[Bid]) -> Result<Vec<Bid>, IntentError> {
        for bid in bids {
            bid.validate()?;
        }
        Ok(Self::rank_bids(bids))
    }

    /// Resolves an FDC3 instrument into a Cross-Chain Intent context.
    /// Integrated with RailProxy intent resolution path (CON-1406).
    pub fn resolve_fdc3_intent(
        instrument: &Fdc3Instrument,
        amount: u64,
        destination: &str,
    ) -> Result<String, String> {
        Self::resolve_fdc3_intent_checked(instrument, amount, destination)
            .map_err(|e| e.to_string())
    }

    /// Resolves an FDC3 instrument into a Cross-Chain Intent context with fail-closed checks.
    pub fn resolve_fdc3_intent_checked(
        instrument: &Fdc3Instrument,
        amount: u64,
        destination: &str,
    ) -> Result<String, IntentError> {
        instrument.validate()?;

        if amount == 0 {
            return Err(IntentError::InvalidAmount(0));
        }

        if destination.trim().is_empty() {
            return Err(IntentError::InvalidDestination(
                "destination cannot be empty or whitespace".to_string(),
            ));
        }
        validate_optional_fdc3_text("destination", Some(destination))
            .map_err(IntentError::InvalidDestination)?;

        let asset_id = if !instrument.conxian_asset_id.trim().is_empty() {
            instrument.conxian_asset_id.trim()
        } else {
            instrument
                .id
                .get("conxian_asset_id")
                .or_else(|| instrument.id.get("FIGI"))
                .or_else(|| instrument.id.get("ISIN"))
                .map(String::as_str)
                .unwrap_or("unmapped")
        };
        let symbol = if !instrument.ticker.trim().is_empty() {
            instrument.ticker.trim()
        } else {
            instrument
                .isin
                .as_deref()
                .or_else(|| instrument.id.get("ticker").map(String::as_str))
                .unwrap_or("unknown")
        };

        Ok(format!(
            "fdc3_intent:{}:{}:{}:{}",
            asset_id,
            symbol,
            amount,
            destination.trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bid_ranking() {
        let bids = vec![
            Bid {
                solver_id: "fast_but_expensive".to_string(),
                amount_sats: 1_000_000,
                estimated_latency_blocks: 1,
                fee_sats: 10_000,
            },
            Bid {
                solver_id: "slow_but_cheap".to_string(),
                amount_sats: 1_000_000,
                estimated_latency_blocks: 10,
                fee_sats: 1_000,
            },
        ];

        let ranked = IntentManager::rank_bids(&bids);
        assert_eq!(ranked[0].solver_id, "fast_but_expensive");

        let ranked_checked = IntentManager::rank_bids_checked(&bids).unwrap();
        assert_eq!(ranked_checked[0].solver_id, "fast_but_expensive");
    }

    #[test]
    fn test_bid_validation_failures() {
        // Empty solver_id
        let b1 = Bid {
            solver_id: "   ".to_string(),
            amount_sats: 100,
            estimated_latency_blocks: 1,
            fee_sats: 10,
        };
        assert_eq!(b1.validate(), Err(IntentError::EmptySolverId));

        // Zero amount_sats
        let b2 = Bid {
            solver_id: "solver1".to_string(),
            amount_sats: 0,
            estimated_latency_blocks: 1,
            fee_sats: 0,
        };
        assert!(matches!(b2.validate(), Err(IntentError::InvalidBid(_))));

        // Zero latency blocks
        let b3 = Bid {
            solver_id: "solver1".to_string(),
            amount_sats: 100,
            estimated_latency_blocks: 0,
            fee_sats: 10,
        };
        assert!(matches!(b3.validate(), Err(IntentError::InvalidBid(_))));

        // Fee exceeding amount
        let b4 = Bid {
            solver_id: "solver1".to_string(),
            amount_sats: 100,
            estimated_latency_blocks: 1,
            fee_sats: 200,
        };
        assert!(matches!(b4.validate(), Err(IntentError::InvalidBid(_))));
    }

    #[test]
    fn test_fdc3_instrument_validation_and_resolution() {
        let valid_instrument = Fdc3Instrument {
            context_type: FDC3_INSTRUMENT_CONTEXT_TYPE.to_string(),
            ticker: "BTC".to_string(),
            name: Some("Bitcoin".to_string()),
            isin: None,
            conxian_asset_id: "asset_001".to_string(),
            id: std::collections::HashMap::new(),
        };

        assert!(valid_instrument.validate().is_ok());
        let wire = valid_instrument.to_json().unwrap();
        assert!(wire.contains("\"type\":\"fdc3.instrument\""));
        assert_eq!(
            Fdc3Instrument::from_json(&wire).unwrap().context_type,
            FDC3_INSTRUMENT_CONTEXT_TYPE
        );
        let wrong_type = Fdc3Instrument {
            context_type: FDC3_PAYMENT_CONTEXT_TYPE.to_string(),
            ..valid_instrument.clone()
        };
        assert!(matches!(
            wrong_type.validate(),
            Err(IntentError::InvalidFdc3Instrument(_))
        ));

        let result =
            IntentManager::resolve_fdc3_intent_checked(&valid_instrument, 100000, "bc1qtest")
                .unwrap();
        assert_eq!(result, "fdc3_intent:asset_001:BTC:100000:bc1qtest");

        // An ISIN-only context is valid FDC3 and must resolve without a ticker.
        let isin_only = Fdc3Instrument {
            context_type: FDC3_INSTRUMENT_CONTEXT_TYPE.to_string(),
            ticker: String::new(),
            name: None,
            isin: Some("US0378331005".to_string()),
            conxian_asset_id: String::new(),
            id: std::collections::HashMap::new(),
        };
        assert!(isin_only.validate().is_ok());
        assert_eq!(
            IntentManager::resolve_fdc3_intent_checked(&isin_only, 42, "bc1qtest").unwrap(),
            "fdc3_intent:unmapped:US0378331005:42:bc1qtest"
        );

        // A standard id-map-only context is valid FDC3.
        let id_only = Fdc3Instrument {
            id: std::collections::HashMap::from([("FIGI".to_string(), "BBG000B9XRY4".to_string())]),
            ..Default::default()
        };
        assert!(id_only.validate().is_ok());

        // A Conxian-internal identifier alone is not a standard FDC3 identifier.
        let internal_only = Fdc3Instrument {
            context_type: FDC3_INSTRUMENT_CONTEXT_TYPE.to_string(),
            ticker: "  ".to_string(),
            name: None,
            isin: None,
            conxian_asset_id: "asset_001".to_string(),
            id: std::collections::HashMap::new(),
        };
        assert!(matches!(
            internal_only.validate(),
            Err(IntentError::InvalidFdc3Instrument(_))
        ));

        // Test zero amount
        assert_eq!(
            IntentManager::resolve_fdc3_intent_checked(&valid_instrument, 0, "bc1qtest"),
            Err(IntentError::InvalidAmount(0))
        );

        // Test empty destination
        assert!(matches!(
            IntentManager::resolve_fdc3_intent_checked(&valid_instrument, 100, "  "),
            Err(IntentError::InvalidDestination(_))
        ));
    }

    #[test]
    fn test_fdc3_payment_validation_and_wire_shape() {
        let payment = Fdc3Payment {
            context_type: FDC3_PAYMENT_CONTEXT_TYPE.to_string(),
            id: std::collections::HashMap::from([(
                "UETR".to_string(),
                "123e4567-e89b-12d3-a456-426614174000".to_string(),
            )]),
            name: Some("ISO 20022 pacs.008 Settlement".to_string()),
            amount: 150_000.0,
            currency: "USD".to_string(),
            debtor: Fdc3Party {
                name: Some("Acme Corp".to_string()),
                account: "GB33BUKB20201555555555".to_string(),
                agent: Some("BUKBGB22".to_string()),
            },
            creditor: Fdc3Party {
                name: Some("Global Treasury Ltd".to_string()),
                account: "US33CHAS021000021".to_string(),
                agent: Some("CHASUS33".to_string()),
            },
            network_routing: Some(std::collections::HashMap::from([(
                "rail".to_string(),
                "RTGS".to_string(),
            )])),
        };

        assert!(payment.validate().is_ok());
        let wire = payment.to_json().unwrap();
        assert!(wire.contains("\"type\":\"fdc3.payment\""));
        assert!(wire.contains("\"networkRouting\""));

        let parsed = Fdc3Payment::from_json(&wire).unwrap();
        assert_eq!(parsed, payment);

        let mut invalid = payment.clone();
        invalid.currency = "usd".to_string();
        assert!(matches!(
            invalid.validate(),
            Err(IntentError::InvalidFdc3Payment(_))
        ));

        let mut invalid = payment.clone();
        invalid.amount = 0.0;
        assert!(matches!(
            invalid.validate(),
            Err(IntentError::InvalidFdc3Payment(_))
        ));

        let mut invalid = payment;
        invalid.creditor.account = "  ".to_string();
        assert!(matches!(
            invalid.validate(),
            Err(IntentError::InvalidFdc3Payment(_))
        ));
    }

    #[test]
    fn test_fdc3_transaction_result_wire_shape() {
        let result = Fdc3TransactionResult {
            context_type: FDC3_TRANSACTION_RESULT_CONTEXT_TYPE.to_string(),
            status: Fdc3TransactionStatus::Created,
            context: Some(serde_json::json!({"type": "fdc3.payment"})),
            message: Some("accepted for settlement".to_string()),
        };
        assert!(result.validate().is_ok());
        let wire = result.to_json().unwrap();
        assert!(wire.contains("\"type\":\"fdc3.transactionResult\""));
        assert!(wire.contains("\"status\":\"Created\""));

        let invalid = Fdc3TransactionResult {
            context_type: "conxian.transactionResult".to_string(),
            ..result
        };
        assert!(matches!(
            invalid.validate(),
            Err(IntentError::InvalidFdc3TransactionResult(_))
        ));
    }

    #[test]
    fn test_intent_error_display() {
        assert_eq!(
            IntentError::InvalidFdc3Instrument("missing ticker".to_string()).to_string(),
            "invalid FDC3 instrument: missing ticker"
        );
        assert_eq!(
            IntentError::InvalidBid("amount zero".to_string()).to_string(),
            "invalid bid parameters: amount zero"
        );
        assert_eq!(
            IntentError::InvalidAmount(0).to_string(),
            "invalid intent amount: 0 (must be > 0)"
        );
        assert_eq!(
            IntentError::InvalidDestination("empty".to_string()).to_string(),
            "invalid intent destination: empty"
        );
        assert_eq!(
            IntentError::EmptySolverId.to_string(),
            "solver ID cannot be empty or whitespace"
        );
    }
}
