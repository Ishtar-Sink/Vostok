//! Data das linhas do "Registro de execução": as novas com data e hora UTC, as antigas só com data (SPEC-104 RF-12, CB-09).

/// Tamanho de uma data `AAAA-MM-DD`.
const DAY_LEN: usize = 10;

/// O dia `AAAA-MM-DD` de uma célula de data do registro; a própria célula em qualquer outro formato.
pub fn record_day(cell: &str) -> &str {
    let Some(day) = cell.get(..DAY_LEN) else {
        return cell;
    };
    let is_day = day.bytes().enumerate().all(|(at, byte)| match at {
        4 | 7 => byte == b'-',
        _ => byte.is_ascii_digit(),
    });
    if is_day {
        day
    } else {
        cell
    }
}

/// Segundos desde 1970-01-01 de uma célula de data do registro: a linha antiga, só com a data, vale
/// a meia-noite UTC daquele dia (CB-09).
pub fn record_seconds(cell: &str) -> Option<i64> {
    if cell.len() == DAY_LEN && record_day(cell) == cell {
        return seconds_of(&format!("{cell}T00:00:00Z"));
    }
    seconds_of(cell)
}

/// Dias desde 1970-01-01 de uma data civil; inverso de `civil_from_days`.
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let month_index = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Segundos desde 1970-01-01 de um `AAAA-MM-DDTHH:MM:SSZ`; `None` em qualquer outro formato.
pub fn seconds_of(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if bytes.len() != 20 {
        return None;
    }
    let separators = [
        (4, b'-'),
        (7, b'-'),
        (10, b'T'),
        (13, b':'),
        (16, b':'),
        (19, b'Z'),
    ];
    if separators.iter().any(|&(at, byte)| bytes[at] != byte) {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<i64> {
        let part = &text[from..to];
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    Some(days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second)
}
