//! Conversion utilities

use chrono::{DateTime, Utc};
use paft::domain::{Exchange, MarketState, Period};
use paft::fundamentals::analysis::{RecommendationAction, RecommendationGrade};
use paft::fundamentals::holders::{InsiderPosition, TransactionType};
use paft::fundamentals::profile::FundKind;
use paft::money::{Currency, IsoCurrency, Money};
use rust_decimal::prelude::ToPrimitive;
use std::str::FromStr;

fn f64_to_decimal_safely(value: f64) -> rust_decimal::Decimal {
    if !value.is_finite() {
        return rust_decimal::Decimal::ZERO;
    }
    let formatted = format!("{value:.4}");
    rust_decimal::Decimal::from_str(&formatted).unwrap_or(rust_decimal::Decimal::ZERO)
}

/// Convert f64 to Money with specified currency
///
/// # Panics
/// Panics if currency metadata is not registered for non-ISO currencies.
#[must_use]
pub fn f64_to_money_with_currency(value: f64, currency: Currency) -> Money {
    // Use string formatting to avoid f64 precision issues; coerce non-finite to zero
    let decimal = f64_to_decimal_safely(value);
    Money::new(decimal, currency).expect("currency metadata available")
}

/// Like `f64_to_money_with_currency` but keeps sub-minor-unit precision.
///
/// `Money::new` rounds to the currency's minor units, which turns real
/// fractional-cent payouts (0.005, 0.052) into different amounts and skews
/// dividend adjustment factors. paft's derived `Deserialize` is the only
/// non-rounding constructor, so build through it. Non-finite input yields zero.
#[must_use]
pub fn f64_to_money_unrounded(value: f64, currency: Currency) -> Money {
    if !value.is_finite() {
        return f64_to_money_with_currency(0.0, currency);
    }
    // Shortest round-trip decimal string; `Decimal::from_f64` would carry binary noise.
    let wire = serde_json::json!({ "amount": value.to_string(), "currency": &currency });
    serde_json::from_value::<Money>(wire)
        .unwrap_or_else(|_| f64_to_money_with_currency(value, currency))
}

/// Undo the f32 -> f64 widening of Yahoo's JSON prices.
///
/// Yahoo serializes prices as f32 (`213.32` arrives as `213.32000732421875`).
/// If `v` is exactly an f32 value, return the f32's shortest decimal; any
/// other value (already-clean f64, NaN) passes through unchanged.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn f32_wire_canonical(v: f64) -> f64 {
    let f = v as f32;
    if f64::from(f) == v {
        f.to_string().parse().unwrap_or(v)
    } else {
        v
    }
}

/// `f64_to_money_unrounded` with the currency-string fallback (USD) of
/// `f64_to_money_with_currency_str`.
#[must_use]
pub fn f64_to_money_unrounded_str(value: f64, currency_str: Option<&str>) -> Money {
    let currency = currency_str
        .and_then(|s| Currency::from_str(s).ok())
        .unwrap_or(Currency::Iso(IsoCurrency::USD));
    f64_to_money_unrounded(value, currency)
}

/// Convert i64 to Money with specified currency (no precision loss)
///
/// # Panics
/// Panics if currency metadata is not registered for non-ISO currencies.
#[must_use]
pub fn i64_to_money_with_currency(value: i64, currency: Currency) -> Money {
    let decimal = rust_decimal::Decimal::from_i128_with_scale(i128::from(value), 0);
    Money::new(decimal, currency).expect("currency metadata available")
}

/// Convert u64 to Money with specified currency (no precision loss)
///
/// # Panics
/// Panics if currency metadata is not registered for non-ISO currencies.
#[must_use]
pub fn u64_to_money_with_currency(value: u64, currency: Currency) -> Money {
    let decimal = rust_decimal::Decimal::from_i128_with_scale(i128::from(value), 0);
    Money::new(decimal, currency).expect("currency metadata available")
}

/// Convert f64 to Money with currency string (parses currency string to Currency enum)
#[must_use]
pub fn f64_to_money_with_currency_str(value: f64, currency_str: Option<&str>) -> Money {
    let currency = currency_str
        .and_then(|s| Currency::from_str(s).ok())
        .unwrap_or(Currency::Iso(IsoCurrency::USD));
    f64_to_money_with_currency(value, currency)
}

/// Convert Money to f64 (loses currency information)
#[must_use]
pub fn money_to_f64(money: &Money) -> f64 {
    money.amount().to_f64().unwrap_or(0.0)
}

/// Extract currency string from Money object
#[must_use]
pub fn money_to_currency_str(money: &Money) -> Option<String> {
    Some(money.currency().to_string())
}

/// Convert i64 timestamp to `DateTime`<Utc>
#[must_use]
pub fn i64_to_datetime(timestamp: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(timestamp, 0).unwrap_or_default()
}

/// Convert `DateTime`<Utc> to i64 timestamp
#[must_use]
pub const fn datetime_to_i64(dt: DateTime<Utc>) -> i64 {
    dt.timestamp()
}

/// Convert String to Exchange enum
#[allow(clippy::single_option_map)]
#[must_use]
pub fn string_to_exchange(s: Option<String>) -> Option<Exchange> {
    s.and_then(|s| {
        // Map Yahoo Finance exchange names to paft Exchange values
        match s.as_str() {
            "NasdaqGS" | "NasdaqCM" | "NasdaqGM" => Some(Exchange::NASDAQ),
            "NYSE" => Some(Exchange::NYSE),
            "AMEX" => Some(Exchange::AMEX),
            "BATS" => Some(Exchange::BATS),
            "OTC" => Some(Exchange::OTC),
            "LSE" => Some(Exchange::LSE),
            "TSE" => Some(Exchange::TSE),
            "HKEX" => Some(Exchange::HKEX),
            "SSE" => Some(Exchange::SSE),
            "SZSE" => Some(Exchange::SZSE),
            "TSX" => Some(Exchange::TSX),
            "ASX" => Some(Exchange::ASX),
            "Euronext" => Some(Exchange::Euronext),
            "XETRA" => Some(Exchange::XETRA),
            "SIX" => Some(Exchange::SIX),
            "BIT" => Some(Exchange::BIT),
            "BME" => Some(Exchange::BME),
            "AEX" => Some(Exchange::AEX),
            "BRU" => Some(Exchange::BRU),
            "LIS" => Some(Exchange::LIS),
            "EPA" => Some(Exchange::EPA),
            "OSL" => Some(Exchange::OSL),
            "STO" => Some(Exchange::STO),
            "CPH" => Some(Exchange::CPH),
            "WSE" => Some(Exchange::WSE),
            "PSE" => Some(Exchange::PSE),
            "BSE" => Some(Exchange::BSE),
            "MOEX" => Some(Exchange::MOEX),
            "BIST" => Some(Exchange::BIST),
            "JSE" => Some(Exchange::JSE),
            "TASE" => Some(Exchange::TASE),
            "BSE_HU" => Some(Exchange::BSE_HU),
            "NSE" => Some(Exchange::NSE),
            "KRX" => Some(Exchange::KRX),
            "SGX" => Some(Exchange::SGX),
            "SET" => Some(Exchange::SET),
            "KLSE" => Some(Exchange::KLSE),
            "PSE_CZ" => Some(Exchange::PSE_CZ),
            "IDX" => Some(Exchange::IDX),
            "HOSE" => Some(Exchange::HOSE),
            _ => Exchange::try_from(s).ok(),
        }
    })
}

/// Convert Exchange to String
#[must_use]
pub fn exchange_to_string(exchange: Option<Exchange>) -> Option<String> {
    exchange.map(|e| e.to_string())
}

/// Convert String to `MarketState` enum
#[must_use]
pub fn string_to_market_state(s: Option<String>) -> Option<MarketState> {
    s.and_then(|s| s.parse().ok())
}

/// Convert `MarketState` to String
#[must_use]
pub fn market_state_to_string(state: Option<MarketState>) -> Option<String> {
    state.map(|s| s.to_string())
}

/// Convert String to `FundKind` enum
#[allow(clippy::single_option_map)]
#[must_use]
pub fn string_to_fund_kind(s: Option<String>) -> Option<FundKind> {
    s.and_then(|s| {
        // Map Yahoo Finance legal types to paft FundKind values
        match s.as_str() {
            "Exchange Traded Fund" => Some(FundKind::Etf),
            "Mutual Fund" => Some(FundKind::MutualFund),
            "Index Fund" => Some(FundKind::IndexFund),
            "Closed-End Fund" => Some(FundKind::ClosedEndFund),
            "Money Market Fund" => Some(FundKind::MoneyMarketFund),
            "Hedge Fund" => Some(FundKind::HedgeFund),
            "Real Estate Investment Trust" => Some(FundKind::Reit),
            "Unit Investment Trust" => Some(FundKind::UnitInvestmentTrust),
            _ => FundKind::try_from(s).ok(),
        }
    })
}

/// Convert `FundKind` to String
#[must_use]
pub fn fund_kind_to_string(kind: Option<FundKind>) -> Option<String> {
    kind.map(|k| k.to_string())
}

/// Convert String to `InsiderPosition` enum
#[must_use]
pub fn string_to_insider_position(s: &str) -> InsiderPosition {
    let token = s.trim();
    let token_nonempty = if token.is_empty() { "UNKNOWN" } else { token };
    token_nonempty.parse().unwrap_or(InsiderPosition::Officer)
}

/// Convert String to `TransactionType` enum
#[must_use]
pub fn string_to_transaction_type(s: &str) -> TransactionType {
    let token = s.trim();
    let token_nonempty = if token.is_empty() { "UNKNOWN" } else { token };
    token_nonempty.parse().unwrap_or(TransactionType::Buy)
}

/// Convert String to Period
#[must_use]
pub fn string_to_period(s: &str) -> Period {
    if s.trim().is_empty() {
        return "UNKNOWN".parse().unwrap_or(Period::Year { year: 1970 });
    }
    s.parse()
        .unwrap_or_else(|_| "UNKNOWN".parse().unwrap_or(Period::Year { year: 1970 }))
}

/// Convert String to `RecommendationGrade` enum
#[must_use]
pub fn string_to_recommendation_grade(s: &str) -> RecommendationGrade {
    let token = s.trim();
    let token_nonempty = if token.is_empty() { "UNKNOWN" } else { token };
    token_nonempty.parse().unwrap_or(RecommendationGrade::Hold)
}

/// Convert String to `RecommendationAction` enum
#[must_use]
pub fn string_to_recommendation_action(s: &str) -> RecommendationAction {
    let token = s.trim();
    let token_nonempty = if token.is_empty() { "UNKNOWN" } else { token };
    token_nonempty
        .parse()
        .unwrap_or(RecommendationAction::Maintain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usd() -> Currency {
        Currency::Iso(IsoCurrency::USD)
    }

    #[test]
    fn unrounded_keeps_sub_cent_amounts() {
        for s in ["0.005", "0.052", "0.185", "0.065", "1.23"] {
            let m = f64_to_money_unrounded(s.parse().unwrap(), usd());
            assert_eq!(m.amount().to_string(), s);
            assert_eq!(m.currency(), &usd());
        }
    }

    #[test]
    fn unrounded_non_finite_is_zero() {
        for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let m = f64_to_money_unrounded(v, usd());
            assert_eq!(m.amount(), rust_decimal::Decimal::ZERO);
            assert_eq!(m.currency(), &usd());
        }
    }

    #[test]
    fn f32_wire_canonical_strips_widening_noise() {
        for (wire, want) in [
            (150.199_996_948_242_2_f64, 150.2_f64),
            (213.320_007_324_218_75, 213.32),
            (0.004_000_000_189_989_805, 0.004),
        ] {
            assert_eq!(f32_wire_canonical(wire), want);
            let m = f64_to_money_unrounded_str(f32_wire_canonical(wire), Some("USD"));
            assert_eq!(m.amount().to_string(), want.to_string());
        }
    }

    #[test]
    fn f32_wire_canonical_leaves_non_f32_values() {
        assert_eq!(f32_wire_canonical(0.0012345), 0.0012345);
        let m = f64_to_money_unrounded_str(f32_wire_canonical(0.0012345), None);
        assert_eq!(m.amount().to_string(), "0.0012345");
        assert!(f32_wire_canonical(f64::NAN).is_nan());
    }

    #[test]
    fn unrounded_str_non_finite_is_zero() {
        for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let m = f64_to_money_unrounded_str(f32_wire_canonical(v), Some("USD"));
            assert_eq!(m.amount(), rust_decimal::Decimal::ZERO);
        }
    }

    #[test]
    fn rounded_helper_still_rounds() {
        let m = f64_to_money_with_currency(0.005, usd());
        assert_eq!(m.amount().to_string(), "0.01");
    }
}
