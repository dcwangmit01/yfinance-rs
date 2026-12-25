use crate::core::conversions::{f32_wire_canonical, f64_to_money_unrounded_str, i64_to_datetime};
use crate::history::wire::QuoteBlock;
use paft::market::responses::history::Candle;

use super::adjust::price_factor_for_row;

pub fn assemble_candles(
    ts: &[i64],
    q: &QuoteBlock,
    adj: &[Option<f64>],
    auto_adjust: bool,
    keepna: bool,
    cum_split_after: &[f64],
    currency: Option<&str>,
) -> Vec<Candle> {
    let mut out = Vec::new();

    for (i, &t) in ts.iter().enumerate() {
        let getter_f64 = |v: &Vec<Option<f64>>| v.get(i).and_then(|x| *x).map(f32_wire_canonical);
        let mut open = getter_f64(&q.open);
        let mut high = getter_f64(&q.high);
        let mut low = getter_f64(&q.low);
        let mut close = getter_f64(&q.close);
        // Yahoo's chart volume is already split-adjusted; never rescale it here.
        let volume0 = q.volume.get(i).and_then(|x| *x);

        let raw_close_val = close.unwrap_or(f64::NAN);

        if auto_adjust {
            let adj_i = adj.get(i).and_then(|x| *x).map(f32_wire_canonical);
            let pf = price_factor_for_row(i, adj_i, close, cum_split_after);

            if let Some(v) = open.as_mut() {
                *v *= pf;
            }
            if let Some(v) = high.as_mut() {
                *v *= pf;
            }
            if let Some(v) = low.as_mut() {
                *v *= pf;
            }
            if let Some(v) = close.as_mut() {
                *v *= pf;
            }

            if let (Some(ov), Some(hv), Some(lv), Some(cv)) = (open, high, low, close) {
                out.push(Candle {
                    ts: i64_to_datetime(t),
                    open: f64_to_money_unrounded_str(ov, currency),
                    high: f64_to_money_unrounded_str(hv, currency),
                    low: f64_to_money_unrounded_str(lv, currency),
                    close: f64_to_money_unrounded_str(cv, currency),
                    close_unadj: if raw_close_val.is_finite() {
                        Some(f64_to_money_unrounded_str(raw_close_val, currency))
                    } else {
                        None
                    },
                    volume: volume0,
                });
            } else if keepna {
                out.push(Candle {
                    ts: i64_to_datetime(t),
                    open: f64_to_money_unrounded_str(open.unwrap_or(f64::NAN), currency),
                    high: f64_to_money_unrounded_str(high.unwrap_or(f64::NAN), currency),
                    low: f64_to_money_unrounded_str(low.unwrap_or(f64::NAN), currency),
                    close: f64_to_money_unrounded_str(close.unwrap_or(f64::NAN), currency),
                    close_unadj: if raw_close_val.is_finite() {
                        Some(f64_to_money_unrounded_str(raw_close_val, currency))
                    } else {
                        None
                    },
                    volume: volume0,
                });
            }
        } else if let (Some(ov), Some(hv), Some(lv), Some(cv)) = (open, high, low, close) {
            out.push(Candle {
                ts: i64_to_datetime(t),
                open: f64_to_money_unrounded_str(ov, currency),
                high: f64_to_money_unrounded_str(hv, currency),
                low: f64_to_money_unrounded_str(lv, currency),
                close: f64_to_money_unrounded_str(cv, currency),
                close_unadj: if raw_close_val.is_finite() {
                    Some(f64_to_money_unrounded_str(raw_close_val, currency))
                } else {
                    None
                },
                volume: volume0,
            });
        } else if keepna {
            out.push(Candle {
                ts: i64_to_datetime(t),
                open: f64_to_money_unrounded_str(open.unwrap_or(f64::NAN), currency),
                high: f64_to_money_unrounded_str(high.unwrap_or(f64::NAN), currency),
                low: f64_to_money_unrounded_str(low.unwrap_or(f64::NAN), currency),
                close: f64_to_money_unrounded_str(close.unwrap_or(f64::NAN), currency),
                close_unadj: if raw_close_val.is_finite() {
                    Some(f64_to_money_unrounded_str(raw_close_val, currency))
                } else {
                    None
                },
                volume: volume0,
            });
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::conversions::money_to_f64;

    #[test]
    fn auto_adjust_passes_yahoo_volume_through_unchanged() {
        let q = QuoteBlock {
            open: vec![Some(100.0); 3],
            high: vec![Some(101.0); 3],
            low: vec![Some(99.0); 3],
            close: vec![Some(100.0); 3],
            volume: vec![Some(18853), Some(7), Some(5)],
        };
        let adj = [Some(4.0), Some(100.0), Some(99.0)];
        let cum_split_after = [0.04, 10.0, 1.0];

        let out = assemble_candles(
            &[1000, 2000, 3000],
            &q,
            &adj,
            true,
            false,
            &cum_split_after,
            Some("USD"),
        );

        let vols: Vec<_> = out.iter().map(|c| c.volume).collect();
        assert_eq!(vols, vec![Some(18853), Some(7), Some(5)]);
    }

    fn one_row(close: f64) -> QuoteBlock {
        QuoteBlock {
            open: vec![Some(close)],
            high: vec![Some(close)],
            low: vec![Some(close)],
            close: vec![Some(close)],
            volume: vec![Some(1)],
        }
    }

    #[test]
    fn unit_factor_keeps_full_precision_and_canonical_wire_value() {
        // 0.1234 and 213.32 as Yahoo sends them: f32 widened to f64.
        for (wire, want) in [
            (f64::from(0.1234_f32), "0.1234"),
            (f64::from(213.32_f32), "213.32"),
            (f64::from(0.004_f32), "0.004"),
        ] {
            let adj = [Some(wire)];
            let out = assemble_candles(
                &[1000],
                &one_row(wire),
                &adj,
                true,
                false,
                &[1.0],
                Some("USD"),
            );
            let c = &out[0];
            assert_eq!(c.close.amount().to_string(), want);
            assert_eq!(c.close_unadj.as_ref().unwrap().amount().to_string(), want);
        }
    }

    #[test]
    fn half_adjustment_keeps_close_unadj_exact() {
        let wire = f64::from(213.32_f32);
        let adj = [Some(wire * 0.5)];
        let out = assemble_candles(
            &[1000],
            &one_row(wire),
            &adj,
            true,
            false,
            &[1.0],
            Some("USD"),
        );
        let c = &out[0];
        assert_eq!(
            c.close_unadj.as_ref().unwrap().amount().to_string(),
            "213.32"
        );
        let got = money_to_f64(&c.close);
        assert!((got - 106.66).abs() / 106.66 < 1e-12, "got {got}");
    }

    #[test]
    fn keepna_nan_maps_to_zero_unadjusted_absent() {
        let q = QuoteBlock {
            open: vec![None],
            high: vec![None],
            low: vec![None],
            close: vec![None],
            volume: vec![None],
        };
        let out = assemble_candles(&[1000], &q, &[None], false, true, &[1.0], Some("USD"));
        let c = &out[0];
        assert_eq!(c.close.amount(), rust_decimal::Decimal::ZERO);
        assert_eq!(c.open.amount(), rust_decimal::Decimal::ZERO);
        assert!(c.close_unadj.is_none());
    }
}
