use crate::core::conversions::{f64_to_money_unrounded, i64_to_datetime};
use crate::history::wire::Events;
use paft::market::action::Action;
use paft::money::Currency;

/// Yahoo keys an event dated before `period1` to the first bar's timestamp; the
/// event's own `date` is the true day, so it wins over the map key.
fn event_ts(key: &str, date: Option<i64>) -> i64 {
    date.or_else(|| key.parse().ok()).unwrap_or(0)
}

#[allow(clippy::cast_possible_truncation)]
pub fn extract_actions(
    events: Option<&Events>,
    currency: &Currency,
) -> (Vec<Action>, Vec<(i64, f64)>) {
    let mut out: Vec<Action> = Vec::new();
    let mut split_events: Vec<(i64, f64)> = Vec::new();

    let Some(ev) = events else {
        return (out, split_events);
    };

    if let Some(divs) = ev.dividends.as_ref() {
        for (k, d) in divs {
            let ts = event_ts(k, d.date);
            if let Some(amount) = d.amount {
                out.push(Action::Dividend {
                    ts: i64_to_datetime(ts),
                    amount: f64_to_money_unrounded(amount, currency.clone()),
                });
            }
        }
    }

    if let Some(gains) = ev.capital_gains.as_ref() {
        for (k, g) in gains {
            let ts = event_ts(k, g.date);
            if let Some(gain) = g.amount {
                out.push(Action::CapitalGain {
                    ts: i64_to_datetime(ts),
                    gain: f64_to_money_unrounded(gain, currency.clone()),
                });
            }
        }
    }

    if let Some(splits) = ev.splits.as_ref() {
        for (k, s) in splits {
            let ts = event_ts(k, s.date);
            let (num, den) = if let (Some(n), Some(d)) = (s.numerator, s.denominator) {
                (n as u32, d as u32)
            } else if let Some(r) = s.split_ratio.as_deref() {
                let mut it = r.split('/');
                let n = it.next().and_then(|x| x.parse::<u32>().ok()).unwrap_or(1);
                let d = it.next().and_then(|x| x.parse::<u32>().ok()).unwrap_or(1);
                (n, d)
            } else {
                (1, 1)
            };

            out.push(Action::Split {
                ts: i64_to_datetime(ts),
                numerator: num,
                denominator: den,
            });

            let ratio = if den == 0 {
                1.0
            } else {
                f64::from(num) / f64::from(den)
            };
            split_events.push((ts, ratio));
        }
    }

    out.sort_by_key(|a| match a {
        Action::Dividend { ts, .. } | Action::Split { ts, .. } | Action::CapitalGain { ts, .. } => {
            ts.timestamp()
        }
    });
    split_events.sort_by_key(|(ts, _)| *ts);

    (out, split_events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::builder::adjust::cumulative_split_after;
    use paft::money::IsoCurrency;
    use serde_json::json;

    const DAY: i64 = 86_400;
    const KEY: i64 = 1_790_000_000;

    fn usd() -> Currency {
        Currency::Iso(IsoCurrency::USD)
    }

    fn events(v: serde_json::Value) -> Events {
        serde_json::from_value(v).unwrap()
    }

    fn ts_of(a: &Action) -> i64 {
        match a {
            Action::Dividend { ts, .. }
            | Action::Split { ts, .. }
            | Action::CapitalGain { ts, .. } => ts.timestamp(),
        }
    }

    #[test]
    fn dividend_date_wins_over_key() {
        let ev =
            events(json!({"dividends": {KEY.to_string(): {"amount": 0.5, "date": KEY - DAY}}}));
        let (out, _) = extract_actions(Some(&ev), &usd());
        assert!(matches!(out[..], [Action::Dividend { .. }]));
        assert_eq!(ts_of(&out[0]), KEY - DAY);
    }

    #[test]
    fn capital_gain_date_wins_over_key() {
        let ev =
            events(json!({"capitalGains": {KEY.to_string(): {"amount": 1.5, "date": KEY - DAY}}}));
        let (out, _) = extract_actions(Some(&ev), &usd());
        assert!(matches!(out[..], [Action::CapitalGain { .. }]));
        assert_eq!(ts_of(&out[0]), KEY - DAY);
    }

    #[test]
    fn split_date_wins_over_key() {
        let ev = events(json!({"splits": {KEY.to_string(): {
            "numerator": 2, "denominator": 1, "date": KEY - DAY
        }}}));
        let (out, splits) = extract_actions(Some(&ev), &usd());
        assert!(matches!(out[..], [Action::Split { .. }]));
        assert_eq!(ts_of(&out[0]), KEY - DAY);
        assert_eq!(splits, vec![(KEY - DAY, 2.0)]);
    }

    #[test]
    fn missing_date_falls_back_to_key() {
        let ev = events(json!({
            "dividends": {KEY.to_string(): {"amount": 0.5}},
            "capitalGains": {(KEY + 1).to_string(): {"amount": 1.5}},
            "splits": {(KEY + 2).to_string(): {"numerator": 2, "denominator": 1}},
        }));
        let (out, splits) = extract_actions(Some(&ev), &usd());
        let ts: Vec<i64> = out.iter().map(ts_of).collect();
        assert_eq!(ts, vec![KEY, KEY + 1, KEY + 2]);
        assert_eq!(splits, vec![(KEY + 2, 2.0)]);
    }

    #[test]
    fn pre_window_split_leaves_cumulative_factor_at_one() {
        let bars: Vec<i64> = (0..5).map(|i| KEY + i * DAY).collect();
        let ev = events(json!({"splits": {KEY.to_string(): {
            "numerator": 2, "denominator": 1, "date": KEY - DAY
        }}}));
        let (_, splits) = extract_actions(Some(&ev), &usd());
        assert_eq!(
            cumulative_split_after(&bars, &splits),
            vec![1.0; bars.len()]
        );
    }

    #[test]
    fn fractional_cent_amounts_are_not_rounded() {
        let ev = events(json!({
            "dividends": {
                KEY.to_string(): {"amount": 0.005, "date": KEY},
                (KEY + DAY).to_string(): {"amount": 0.052, "date": KEY + DAY},
            },
            "capitalGains": {(KEY + 2 * DAY).to_string(): {"amount": 0.185, "date": KEY + 2 * DAY}},
        }));
        let (out, _) = extract_actions(Some(&ev), &usd());
        let amounts: Vec<String> = out
            .iter()
            .map(|a| match a {
                Action::Dividend { amount, .. } => amount.amount().to_string(),
                Action::CapitalGain { gain, .. } => gain.amount().to_string(),
                Action::Split { .. } => unreachable!("no splits in fixture"),
            })
            .collect();
        assert_eq!(amounts, ["0.005", "0.052", "0.185"]);
    }
}
