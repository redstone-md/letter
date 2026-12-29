use icu_decimal::{DecimalFormatter, input::Decimal, options::DecimalFormatterOptions};
use icu_locale_core::Locale;
use icu_plurals::{PluralCategory, PluralRules, PluralRulesOptions};

use super::{
    Rules,
    data::{held, provider},
};

pub struct Numbers {
    plurals: PluralRules,
    decimals: DecimalFormatter,
}

impl Numbers {
    pub fn read(locale: &Locale) -> Self {
        // The script does not change them, and the data has none for `sr-Latn`.
        let language = Locale::from(locale.id.language);
        Self {
            plurals: held(PluralRules::try_new_with_buffer_provider(
                provider(),
                (&language).into(),
                PluralRulesOptions::default(),
            )),
            decimals: held(DecimalFormatter::try_new_with_buffer_provider(
                provider(),
                locale.into(),
                DecimalFormatterOptions::default(),
            )),
        }
    }
}

impl Rules {
    /// The CLDR name of the form that a noun takes after this number: `zero`,
    /// `one`, `two`, `few`, `many` or `other`.
    pub fn plural(&self, count: u64) -> &'static str {
        match self.numbers.plurals.category_for(count) {
            PluralCategory::Zero => "zero",
            PluralCategory::One => "one",
            PluralCategory::Two => "two",
            PluralCategory::Few => "few",
            PluralCategory::Many => "many",
            PluralCategory::Other => "other",
        }
    }

    /// `120,341`, `120.341` or `120 341`.
    pub fn number(&self, number: u64) -> String {
        let number = Decimal::from(number);
        self.numbers.decimals.format_to_string(&number)
    }

    /// One place behind the point, or the comma. Large and whole numbers need
    /// none.
    pub fn decimal(&self, number: f64) -> String {
        let is_whole = number >= 100. || (number * 10.).round() % 10. == 0.;
        let text = format!("{number:.*}", usize::from(!is_whole));
        match Decimal::try_from_str(&text) {
            Ok(number) => self.numbers.decimals.format_to_string(&number),
            // Not a number, or infinite.
            Err(_) => text,
        }
    }
}
