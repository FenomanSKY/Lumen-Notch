// [Diubah oleh Gemini - 2026-12-08] Kalkulator jadwal salat Kemenag 100% astronomi offline (Subuh -20°, Isya -18°, Ashar Syafi'i)

use chrono::{Datelike, NaiveDate, NaiveTime, Timelike};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrayerName {
    Subuh,
    Dzuhur,
    Ashar,
    Maghrib,
    Isya,
}

impl PrayerName {
    pub fn label(self) -> &'static str {
        match self {
            Self::Subuh => "Subuh",
            Self::Dzuhur => "Dzuhur",
            Self::Ashar => "Ashar",
            Self::Maghrib => "Maghrib",
            Self::Isya => "Isya",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrayerSchedule {
    pub subuh_min: u16,
    pub dzuhur_min: u16,
    pub ashar_min: u16,
    pub maghrib_min: u16,
    pub isya_min: u16,
}

impl PrayerSchedule {
    pub fn entries(self) -> [(PrayerName, u16); 5] {
        [
            (PrayerName::Subuh, self.subuh_min),
            (PrayerName::Dzuhur, self.dzuhur_min),
            (PrayerName::Ashar, self.ashar_min),
            (PrayerName::Maghrib, self.maghrib_min),
            (PrayerName::Isya, self.isya_min),
        ]
    }

    /// Menentukan waktu salat berikutnya berdasarkan jam lokal saat ini.
    pub fn next_after(self, now: NaiveTime) -> (PrayerName, u16, u16) {
        let now_min = (now.hour() * 60 + now.minute()) as u16;
        for (name, target) in self.entries() {
            if target > now_min {
                return (name, target, target - now_min);
            }
        }
        // Setelah Isya -> Subuh esok hari
        let mins_left = (24 * 60 - now_min) + self.subuh_min;
        (PrayerName::Subuh, self.subuh_min, mins_left)
    }

    pub fn format_next(self, now: NaiveTime) -> String {
        let (name, target, _) = self.next_after(now);
        format!("{} {}", name.label(), format_hm(target))
    }
}

pub fn format_hm(total_minutes: u16) -> String {
    let m = total_minutes % (24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Koordinat default Jakarta (-6.2088, 106.8456, UTC+7) standar Kemenag RI.
pub const DEFAULT_LAT_DEG: f64 = -6.2088;
pub const DEFAULT_LON_DEG: f64 = 106.8456;
pub const DEFAULT_TZ_HOURS: f64 = 7.0;

/// Menghitung 5 waktu salat Kemenag (Fajr -20°, Isha -18°, Ashar Syafi'i + ihtiyati 2 menit).
pub fn calculate_kemenag(date: NaiveDate, lat_deg: f64, lon_deg: f64, tz_hours: f64) -> PrayerSchedule {
    let jd = julian_day(date.year(), date.month() as i32, date.day() as i32);
    let d = jd - 2_451_545.0;

    // Posisi matahari (NOAA / Jean Meeus ringkas)
    let g = (357.529 + 0.985_600_28 * d).rem_euclid(360.0);
    let q = (280.459 + 0.985_647_36 * d).rem_euclid(360.0);
    let l = (q + 1.915 * g.to_radians().sin() + 0.020 * (2.0 * g).to_radians().sin()).rem_euclid(360.0);
    let e = 23.439 - 0.000_000_36 * d;

    let ra = (e.to_radians().cos() * l.to_radians().sin())
        .atan2(l.to_radians().cos())
        .to_degrees()
        .rem_euclid(360.0)
        / 15.0;
    let decl = (e.to_radians().sin() * l.to_radians().sin()).asin();
    let eqt = normalize_hours(q / 15.0 - ra);

    // Transit matahari (Dzuhur astronomi)
    let transit = 12.0 + tz_hours - lon_deg / 15.0 - eqt;
    let lat = lat_deg.to_radians();

    let subuh_h = transit - hour_angle_for_alt(lat, decl, (-20.0_f64).to_radians());
    let dzuhur_h = transit + (2.0 / 60.0); // ihtiyati 2 menit
    let ashar_alt = (1.0 / (1.0 + (lat - decl).abs().tan())).atan();
    let ashar_h = transit + hour_angle_for_alt(lat, decl, ashar_alt) + (2.0 / 60.0);
    let maghrib_h = transit + hour_angle_for_alt(lat, decl, (-0.8333_f64).to_radians()) + (2.0 / 60.0);
    let isya_h = transit + hour_angle_for_alt(lat, decl, (-18.0_f64).to_radians()) + (2.0 / 60.0);

    PrayerSchedule {
        subuh_min: hours_to_minutes(subuh_h + (2.0 / 60.0)),
        dzuhur_min: hours_to_minutes(dzuhur_h),
        ashar_min: hours_to_minutes(ashar_h),
        maghrib_min: hours_to_minutes(maghrib_h),
        isya_min: hours_to_minutes(isya_h),
    }
}

fn julian_day(mut year: i32, mut month: i32, day: i32) -> f64 {
    if month <= 2 {
        year -= 1;
        month += 12;
    }
    let a = (year as f64 / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (year as f64 + 4716.0)).floor()
        + (30.6001 * (month as f64 + 1.0)).floor()
        + day as f64
        + b
        - 1524.5
}

fn normalize_hours(mut h: f64) -> f64 {
    while h > 12.0 {
        h -= 24.0;
    }
    while h < -12.0 {
        h += 24.0;
    }
    h
}

fn hour_angle_for_alt(lat: f64, decl: f64, alt: f64) -> f64 {
    let cos_h = ((alt.sin() - lat.sin() * decl.sin()) / (lat.cos() * decl.cos())).clamp(-1.0, 1.0);
    cos_h.acos().to_degrees() / 15.0
}

fn hours_to_minutes(hours: f64) -> u16 {
    let total = (hours.rem_euclid(24.0) * 60.0).round() as i32;
    total.clamp(0, 24 * 60 - 1) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jakarta_december_schedule_is_astronomically_ordered_and_realistic() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let sched = calculate_kemenag(date, DEFAULT_LAT_DEG, DEFAULT_LON_DEG, DEFAULT_TZ_HOURS);
        assert!(sched.subuh_min >= 4 * 60 && sched.subuh_min <= 4 * 60 + 35, "Subuh Jakarta Des: {}", format_hm(sched.subuh_min));
        assert!(sched.dzuhur_min >= 11 * 60 + 35 && sched.dzuhur_min <= 12 * 60 + 10, "Dzuhur Jakarta Des: {}", format_hm(sched.dzuhur_min));
        assert!(sched.ashar_min >= 15 * 60 && sched.ashar_min <= 15 * 60 + 35, "Ashar Jakarta Des: {}", format_hm(sched.ashar_min));
        assert!(sched.maghrib_min >= 17 * 60 + 45 && sched.maghrib_min <= 18 * 60 + 20, "Maghrib Jakarta Des: {}", format_hm(sched.maghrib_min));
        assert!(sched.isya_min >= 19 * 60 && sched.isya_min <= 19 * 60 + 40, "Isya Jakarta Des: {}", format_hm(sched.isya_min));
        assert!(sched.subuh_min < sched.dzuhur_min);
        assert!(sched.dzuhur_min < sched.ashar_min);
        assert!(sched.ashar_min < sched.maghrib_min);
        assert!(sched.maghrib_min < sched.isya_min);
    }

    #[test]
    fn next_prayer_wraps_to_subuh_after_isya() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let sched = calculate_kemenag(date, DEFAULT_LAT_DEG, DEFAULT_LON_DEG, DEFAULT_TZ_HOURS);
        let (name, _, mins_left) = sched.next_after(NaiveTime::from_hms_opt(23, 0, 0).unwrap());
        assert_eq!(name, PrayerName::Subuh);
        assert!(mins_left > 240 && mins_left < 400);
    }
}
