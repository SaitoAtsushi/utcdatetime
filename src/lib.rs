//! エポックタイムと日時を扱う型やメソッドを提供する。
//! タイムゾーンは UTC のみを仮定する。

use std::default::Default;
use std::fmt::Display;
use std::iter::Iterator;
use std::str::FromStr;
use std::time::SystemTime;
use std::time::SystemTimeError;
use std::time::UNIX_EPOCH;

/// UNIX EPOCH からの秒数を格納する型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EpochTime(u64);

impl EpochTime {
    /// 秒数を与えてエポックタイムを生成する。
    pub fn new(value: u64) -> Self {
        EpochTime(value)
    }

    /// 現在時刻のエポックタイムを生成する。
    /// 現在時刻の取得に失敗した場合はゼロ秒として生成する。
    pub fn now() -> Self {
        match SystemTime::now().try_into() {
            Ok(n) => n,
            Err(_) => 0.into(),
        }
    }

    /// エポックタイムの秒数を整数として取り出す。
    pub fn to_seconds(&self) -> u64 {
        self.0
    }
}

impl TryFrom<SystemTime> for EpochTime {
    type Error = SystemTimeError;

    fn try_from(value: SystemTime) -> Result<Self, Self::Error> {
        Ok(EpochTime(value.duration_since(UNIX_EPOCH)?.as_secs()))
    }
}

fn date_to_days(y: u16, m: u8, d: u8) -> u32 {
    let y = y as i32 - if m <= 2 { 1 } else { 0 };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = (y - era * 400) as u32;
    let doy = (if m > 2 { m - 3 } else { m + 9 }) as u32;
    let doy = (153 * doy + 2) / 5 + d as u32 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146097 + doe as i32 - 719468) as u32
}

impl From<&DateTime> for EpochTime {
    fn from(value: &DateTime) -> Self {
        EpochTime::new(
            date_to_days(value.year, value.month, value.day) as u64 * 24 * 60 * 60
                + value.hour as u64 * 60 * 60
                + value.minute as u64 * 60
                + value.second as u64,
        )
    }
}

impl From<u64> for EpochTime {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl Default for EpochTime {
    fn default() -> Self {
        EpochTime::now()
    }
}

/// 日時を格納する型。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DateTime {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
}

impl DateTime {
    /// 現在の時刻を取得して日時を生成する。
    /// 現在時刻の取得に失敗した場合はエポックタイムとして生成する。
    pub fn now() -> DateTime {
        (&EpochTime::now()).into()
    }

    /// 各要素から日時を生成する。
    /// 与えられた各要素の数値が日時として不適当な場合に `None` になる。
    ///
    /// 年が 1970 年 (エポック) から 9999 年の間に制限されていることに注意せよ。
    /// また、 ISO 8601 よりやや厳しい RFC 3339 を基礎にしている。
    /// 24時などは受け付けない。
    pub fn new(year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> Option<Self> {
        let year = Some(year).filter(|x| (1970..=9999).contains(x))?;
        let month = Some(month).filter(|x| (1..=12).contains(x))?;
        let day = Some(day).filter(|x| {
            (1..=DAYS_IN_MONTH[month as usize - 1] as u8
                + u8::from(is_leap_year(year) && month == 2))
                .contains(x)
        })?;
        let hour = Some(hour).filter(|x| (0..=23).contains(x))?;
        let minute = Some(minute).filter(|x| (0..=59).contains(x))?;
        let second =
            Some(second).filter(|x| (0..=59 + u8::from(hour == 23 && minute == 59)).contains(x))?;
        Some(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        })
    }

    /// MS-DOS のファイルシステムで使われていた日時表現形式で返す。
    /// この形式は ZIP アーカイブの日付フィールドなどで使われている。
    pub fn dos_time(&self) -> u32 {
        if self.year >= 1980 {
            ((self.year - 1980) as u32) << 25
                | (self.month as u32).wrapping_shl(21)
                | ((self.day as u32) << 16)
                | ((self.hour as u32) << 11)
                | ((self.minute as u32) << 5)
                | ((self.second as u32) >> 1)
        } else {
            0
        }
    }
}

impl Default for DateTime {
    fn default() -> Self {
        DateTime::now()
    }
}

const fn is_leap_year(year: u16) -> bool {
    year.is_multiple_of(4) & (!year.is_multiple_of(100) | year.is_multiple_of(400))
}

const DAYS_IN_MONTH: [u16; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

impl From<&EpochTime> for DateTime {
    fn from(et: &EpochTime) -> Self {
        let second = (et.0 % 60) as u8;
        let rest = et.0 / 60;
        let minute = (rest % 60) as u8;
        let rest = rest / 60;
        let hour = (rest % 24) as u8;
        let days_since_epoch = rest / 24;

        // 1970/1/1 から 0000/3/1 までの日数を足す
        // (1970年分の通算日数 + 1月と2月の日数 31+28)
        let total_days = days_since_epoch + 719468;

        // 400年周期 (146097日) での計算
        let era = total_days / 146097;
        let doe = total_days % 146097; // era内での経過日数

        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let mut year = (yoe + era * 400) as i32;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // 年内での経過日数 (3/1起点)

        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;

        // 1月・2月の場合は年を調整
        if month <= 2 {
            year += 1;
        }

        DateTime {
            year: year as u16,
            month,
            day,
            hour,
            minute,
            second,
        }
    }
}

impl From<EpochTime> for DateTime {
    fn from(et: EpochTime) -> Self {
        From::<&EpochTime>::from(&et)
    }
}

impl Display for DateTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

/// 日付の文字列表現をパースするときのエラー。
/// エラーの詳細は区別しない。
#[derive(Debug)]
pub struct DateTimeParseError;

impl FromStr for DateTime {
    type Err = DateTimeParseError;

    /// 文字列から日付を解釈するが
    /// [RFC3339 の date-time](https://www.rfc-editor.org/rfc/rfc3339#page-8)
    /// から秒の小数点表記を除き、タイムゾーンは UTC のみに限定する。
    /// また、区切りに使う文字 `T` `Z` は大文字のみ。
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.as_bytes() {
            [
                y1,
                y2,
                y3,
                y4,
                b'-',
                mo1,
                mo2,
                b'-',
                d1,
                d2,
                b'T',
                h1,
                h2,
                b':',
                mi1,
                mi2,
                b':',
                s1,
                s2,
                b'Z',
            ] if [y1, y2, y3, y4, mo1, mo2, d1, d2, h1, h2, mi1, mi2, s1, s2]
                .iter()
                .all(|&&x| x.is_ascii_digit()) =>
            {
                Ok(Self {
                    year: s[0..4].parse().map_err(|_| DateTimeParseError)?,
                    month: s[5..7].parse().map_err(|_| DateTimeParseError)?,
                    day: s[8..10].parse().map_err(|_| DateTimeParseError)?,
                    hour: s[11..13].parse().map_err(|_| DateTimeParseError)?,
                    minute: s[14..16].parse().map_err(|_| DateTimeParseError)?,
                    second: s[17..19].parse().map_err(|_| DateTimeParseError)?,
                })
            }
            _ => Err(DateTimeParseError),
        }
    }
}
