use rusty_money::{FastMoney, FormattableCurrency, Locale, Money as DecimalMoney};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AssetCurrency;

impl FormattableCurrency for AssetCurrency {
    fn to_string(&self) -> String {
        "UNIT".to_owned()
    }

    fn exponent(&self) -> u32 {
        4
    }

    fn code(&self) -> &'static str {
        "UNIT"
    }

    fn locale(&self) -> Locale {
        Locale::EnUs
    }

    fn symbol(&self) -> &'static str {
        ""
    }

    fn symbol_first(&self) -> bool {
        true
    }
}

static ASSET_CURRENCY: AssetCurrency = AssetCurrency;

/// The input represents one unspecified asset, so all balances use one neutral four-decimal
/// currency marker. `rusty_money::FastMoney` stores exact four-decimal minor units in an `i64`.
pub(crate) type Money = FastMoney<'static, AssetCurrency>;

pub(crate) fn zero() -> Money {
    Money::from_minor(0, &ASSET_CURRENCY)
}

pub(crate) fn parse_decimal(value: &str) -> Option<Money> {
    let decimal = DecimalMoney::from_str(value, &ASSET_CURRENCY).ok()?;
    Money::from_money(decimal).ok()
}

pub(crate) fn parse_positive_amount(value: &str) -> Option<Money> {
    let value = value.trim();
    let fractional_digits = value
        .split_once('.')
        .map_or(0, |(_, fractional)| fractional.len());
    if fractional_digits > ASSET_CURRENCY.exponent() as usize {
        return None;
    }

    let amount = parse_decimal(value)?;
    amount.is_positive().then_some(amount)
}

pub(crate) fn format_four_decimals(value: &Money) -> String {
    format!("{:.4}", value.to_money().amount())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_exact_decimal_amounts() {
        let value = parse_decimal("12.3456").unwrap();

        assert_eq!(value.minor_units(), 123_456);
        assert_eq!(format_four_decimals(&value), "12.3456");
    }

    #[test]
    fn decimal_arithmetic_does_not_use_binary_floating_point() {
        let balance = parse_decimal("0.3")
            .unwrap()
            .sub(parse_decimal("0.1").unwrap())
            .unwrap();

        assert_eq!(balance, parse_decimal("0.2").unwrap());
    }

    #[test]
    fn rejects_values_outside_the_decimal_range() {
        assert!(parse_decimal("922337203685477.5808").is_none());
        assert!(parse_decimal("-922337203685477.5809").is_none());
    }

    #[test]
    fn positive_amounts_enforce_currency_precision() {
        assert!(parse_positive_amount(" 1.2345 ").is_some());
        assert!(parse_positive_amount("1.23456").is_none());
        assert!(parse_positive_amount("0").is_none());
        assert!(parse_positive_amount("-1").is_none());
    }
}
