//! Mozilla Fluent (`.ftl`) localization loader with embedded defaults and RTL support.

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use std::collections::HashMap;
use std::path::Path;
use unic_langid::LanguageIdentifier;

/// Embedded English source of truth (`en-US`).
const EN_US_FTL: &str = include_str!("../../../locales/en-US/parget.ftl");
/// Embedded Hindi locale sample (`hi-IN`).
const HI_IN_FTL: &str = include_str!("../../../locales/hi-IN/parget.ftl");
/// Embedded Arabic RTL locale sample (`ar`).
const AR_FTL: &str = include_str!("../../../locales/ar/parget.ftl");

/// Active Fluent localizer with automatic fallback to `en-US`.
pub struct Localizer {
    active_locale: String,
    bundle: FluentBundle<FluentResource>,
    fallback: FluentBundle<FluentResource>,
}

impl std::fmt::Debug for Localizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Localizer")
            .field("active_locale", &self.active_locale)
            .field("is_rtl", &self.is_rtl())
            .finish()
    }
}

impl Localizer {
    /// Creates a localizer for the requested BCP-47 locale tag.
    #[must_use]
    pub fn new(locale: &str) -> Self {
        let fallback = build_bundle("en-US", EN_US_FTL);
        let source = match locale {
            "hi-IN" | "hi" => HI_IN_FTL,
            "ar" | "ar-SA" | "ar-EG" => AR_FTL,
            _ => EN_US_FTL,
        };
        let bundle = build_bundle(locale, source);
        Self {
            active_locale: locale.to_string(),
            bundle,
            fallback,
        }
    }

    /// Loads an external `.ftl` file from disk for the given locale.
    #[must_use]
    pub fn from_file(locale: &str, path: &Path) -> Self {
        let fallback = build_bundle("en-US", EN_US_FTL);
        let content = std::fs::read_to_string(path).unwrap_or_else(|_| EN_US_FTL.to_string());
        let bundle = build_bundle(locale, &content);
        Self {
            active_locale: locale.to_string(),
            bundle,
            fallback,
        }
    }

    /// Active locale tag.
    #[must_use]
    pub fn locale(&self) -> &str {
        &self.active_locale
    }

    /// Supported built-in locale tags.
    #[must_use]
    pub const fn supported_locales() -> &'static [&'static str] {
        &["en-US", "hi-IN", "ar"]
    }

    /// Returns `true` for right-to-left locales (Arabic, Hebrew, Persian, Urdu).
    #[must_use]
    pub fn is_rtl(&self) -> bool {
        let base = self
            .active_locale
            .split('-')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        matches!(base.as_str(), "ar" | "he" | "fa" | "ur")
    }

    /// Resolves a message key without arguments, falling back to `en-US` and then the key itself.
    #[must_use]
    pub fn t(&self, key: &str) -> String {
        format_from_bundle(&self.bundle, key, None)
            .or_else(|| format_from_bundle(&self.fallback, key, None))
            .unwrap_or_else(|| key.to_string())
    }

    /// Resolves a message key with string/numeric template variables.
    #[must_use]
    pub fn t_args(&self, key: &str, vars: &[(&str, &str)]) -> String {
        let mut map = HashMap::with_capacity(vars.len());
        for (k, v) in vars {
            map.insert(*k, *v);
        }
        format_from_bundle(&self.bundle, key, Some(&map))
            .or_else(|| format_from_bundle(&self.fallback, key, Some(&map)))
            .unwrap_or_else(|| key.to_string())
    }
}

fn build_bundle(locale: &str, source: &str) -> FluentBundle<FluentResource> {
    let lang: LanguageIdentifier = locale
        .parse()
        .unwrap_or_else(|_| "en-US".parse().unwrap_or_default());
    let mut bundle = FluentBundle::new(vec![lang]);
    // Disable bidi isolation characters so plain text assertions and egui labels stay clean.
    bundle.set_use_isolating(false);
    if let Ok(resource) = FluentResource::try_new(source.to_string()) {
        let _ = bundle.add_resource(resource);
    }
    bundle
}

fn format_from_bundle(
    bundle: &FluentBundle<FluentResource>,
    key: &str,
    vars: Option<&HashMap<&str, &str>>,
) -> Option<String> {
    let msg = bundle.get_message(key)?;
    let pattern = msg.value()?;
    let mut errors = Vec::new();
    let args = vars.map(|map| {
        let mut fa = FluentArgs::new();
        for (k, v) in map {
            fa.set(*k, FluentValue::from(*v));
        }
        fa
    });
    let out = bundle.format_pattern(pattern, args.as_ref(), &mut errors);
    Some(out.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_locales_fallback_and_rtl() {
        let en = Localizer::new("en-US");
        assert_eq!(en.t("app-name"), "Parget");
        assert!(!en.is_rtl());
        assert_eq!(
            en.t_args("updater-available", &[("version", "1.2.0")]),
            "Update available: 1.2.0"
        );

        let ar = Localizer::new("ar");
        assert!(ar.is_rtl());
        assert_eq!(ar.t("nav-overview"), "نظرة عامة");
        // Missing key falls back to en-US
        assert_eq!(ar.t("status-idle-sleep"), "0% GPU Idle Sleep");

        let hi = Localizer::new("hi-IN");
        assert!(!hi.is_rtl());
        assert_eq!(hi.t("nav-widgets"), "विजेट्स");
    }
}
