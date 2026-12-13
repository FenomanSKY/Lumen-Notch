// [Diubah oleh Gemini - 2026-12-09] Pencatat Keuangan Lokal (100% offline) & Konverter Kurs (IDR/USD/EUR/JPY/SGD/MYR)

use crate::guard::write_atomic;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TxKind {
    Income,
    Expense,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinanceEntry {
    pub id: String,
    pub kind: TxKind,
    pub amount_idr: i64,
    pub label: String,
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FinanceLedger {
    pub entries: Vec<FinanceEntry>,
    /// Nilai tukar terhadap 1 USD (offline fallback yang bisa diperbarui live lewat `frankfurter.dev`).
    pub rates_per_usd: BTreeMap<String, f64>,
    pub selected_currency_idx: usize,
    pub converter_amount_usd: f64,
}

pub const CURRENCIES: [&str; 6] = ["IDR", "USD", "EUR", "JPY", "SGD", "MYR"];

impl Default for FinanceLedger {
    fn default() -> Self {
        let mut rates = BTreeMap::new();
        rates.insert("USD".to_string(), 1.0);
        rates.insert("IDR".to_string(), 16_200.0);
        rates.insert("EUR".to_string(), 0.92);
        rates.insert("JPY".to_string(), 151.0);
        rates.insert("SGD".to_string(), 1.34);
        rates.insert("MYR".to_string(), 4.45);
        Self {
            entries: Vec::new(),
            rates_per_usd: rates,
            selected_currency_idx: 0, // IDR
            converter_amount_usd: 100.0,
        }
    }
}

impl FinanceLedger {
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Lumen").join("finance.json")
    }

    pub fn load_or_default(path: &Path) -> Self {
        let mut led = fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .unwrap_or_default();
        if led.rates_per_usd.is_empty() {
            led.rates_per_usd = Self::default().rates_per_usd;
        }
        led
    }

    pub fn save_atomic(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(path, &bytes)
    }

    pub fn add_entry(&mut self, kind: TxKind, amount_idr: i64, label: &str, date: &str) {
        if amount_idr <= 0 {
            return;
        }
        self.entries.insert(
            0,
            FinanceEntry {
                id: format!("tx-{}-{}", date, self.entries.len() + 1),
                kind,
                amount_idr,
                label: label.trim().chars().take(36).collect(),
                date: date.to_string(),
            },
        );
        self.entries.truncate(500);
    }

    pub fn balance_idr(&self) -> i64 {
        self.entries.iter().fold(0i64, |acc, e| match e.kind {
            TxKind::Income => acc.saturating_add(e.amount_idr),
            TxKind::Expense => acc.saturating_sub(e.amount_idr),
        })
    }

    pub fn total_expense_idr(&self) -> i64 {
        self.entries
            .iter()
            .filter(|e| e.kind == TxKind::Expense)
            .map(|e| e.amount_idr)
            .sum()
    }

    pub fn convert(&self, amount: f64, from: &str, to: &str) -> f64 {
        let r_from = self.rates_per_usd.get(from).copied().unwrap_or(1.0).max(0.0001);
        let r_to = self.rates_per_usd.get(to).copied().unwrap_or(1.0);
        (amount / r_from) * r_to
    }

    pub fn cycle_currency(&mut self) {
        self.selected_currency_idx = (self.selected_currency_idx + 1) % CURRENCIES.len();
    }

    pub fn selected_currency(&self) -> &'static str {
        CURRENCIES
            .get(self.selected_currency_idx)
            .copied()
            .unwrap_or("IDR")
    }
}

pub fn format_idr_compact(val: i64) -> String {
    let sign = if val < 0 { "-" } else { "" };
    let abs = val.unsigned_abs();
    if abs >= 1_000_000 {
        format!("{sign}Rp {:.1} jt", (abs as f64) / 1_000_000.0)
    } else if abs >= 1_000 {
        format!("{sign}Rp {} rb", abs / 1_000)
    } else {
        format!("{sign}Rp {abs}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ledger_balance_and_currency_conversion_work_offline() {
        let mut led = FinanceLedger::default();
        led.add_entry(TxKind::Income, 500_000, "Proyek", "2026-12-09");
        led.add_entry(TxKind::Expense, 50_000, "Kopi & makan", "2026-12-09");
        assert_eq!(led.balance_idr(), 450_000);
        assert_eq!(format_idr_compact(led.balance_idr()), "Rp 450 rb");
        let idr = led.convert(10.0, "USD", "IDR");
        assert!((idr - 162_000.0).abs() < 1.0);
    }
}
