//! Manual order as fractional index keys: strings that sort in order and leave
//! room between any two neighbors, so moving an item rewrites only that item.
//! The format matches the `fractional-indexing` package the web app uses: an
//! integer part whose first character encodes its length, then an optional
//! fraction without trailing zeros.

use anyhow::{Context, Result, bail, ensure};

const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const SMALLEST: &str = "A00000000000000000000000000";

fn digit(c: u8) -> Result<usize> {
    DIGITS
        .iter()
        .position(|&d| d == c)
        .context("invalid rank character")
}

fn integer_len(head: u8) -> Result<usize> {
    Ok(match head {
        b'a'..=b'z' => (head - b'a') as usize + 2,
        b'A'..=b'Z' => (b'Z' - head) as usize + 2,
        _ => bail!("invalid rank"),
    })
}

fn integer_part(key: &str) -> Result<&str> {
    let len = integer_len(*key.as_bytes().first().context("empty rank")?)?;
    key.get(..len).context("invalid rank")
}

/// Fails unless `key` is a well-formed rank.
pub fn validate(key: &str) -> Result<()> {
    ensure!(key.is_ascii() && key != SMALLEST, "invalid rank");
    let fraction = &key[integer_part(key)?.len()..];
    ensure!(!fraction.ends_with('0'), "invalid rank");
    for c in key.bytes().skip(1) {
        digit(c)?;
    }
    Ok(())
}

/// A fraction between `a` and `b` (open-ended when `b` is None).
fn midpoint(a: &str, b: Option<&str>) -> Result<String> {
    if let Some(b) = b {
        let common = a
            .bytes()
            .chain(std::iter::repeat(b'0'))
            .zip(b.bytes())
            .take_while(|(x, y)| x == y)
            .count();
        if common > 0 {
            let rest = midpoint(a.get(common..).unwrap_or(""), Some(&b[common..]))?;
            return Ok(format!("{}{rest}", &b[..common]));
        }
    }
    let da = a.bytes().next().map(digit).transpose()?.unwrap_or(0);
    let db = match b {
        Some(b) => digit(*b.as_bytes().first().context("invalid rank")?)?,
        None => DIGITS.len(),
    };
    if db - da > 1 {
        return Ok((DIGITS[(da + db).div_ceil(2)] as char).to_string());
    }
    match b {
        Some(b) if b.len() > 1 => Ok(b[..1].to_owned()),
        _ => Ok(format!(
            "{}{}",
            DIGITS[da] as char,
            midpoint(a.get(1..).unwrap_or(""), None)?
        )),
    }
}

fn increment(int: &str) -> Option<String> {
    let (head, digits) = int.as_bytes().split_first()?;
    let mut digits = digits.to_vec();
    for d in digits.iter_mut().rev() {
        let next = digit(*d).ok()? + 1;
        if next < DIGITS.len() {
            *d = DIGITS[next];
            return Some(format!(
                "{}{}",
                *head as char,
                String::from_utf8(digits).ok()?
            ));
        }
        *d = b'0';
    }
    match head {
        b'Z' => Some("a0".into()),
        b'z' => None,
        _ => {
            let head = head + 1;
            if head > b'a' {
                digits.push(b'0');
            } else {
                digits.pop();
            }
            Some(format!(
                "{}{}",
                head as char,
                String::from_utf8(digits).ok()?
            ))
        }
    }
}

fn decrement(int: &str) -> Option<String> {
    let last = *DIGITS.last()?;
    let (head, digits) = int.as_bytes().split_first()?;
    let mut digits = digits.to_vec();
    for d in digits.iter_mut().rev() {
        let pos = digit(*d).ok()?;
        if pos > 0 {
            *d = DIGITS[pos - 1];
            return Some(format!(
                "{}{}",
                *head as char,
                String::from_utf8(digits).ok()?
            ));
        }
        *d = last;
    }
    match head {
        b'a' => Some(format!("Z{}", last as char)),
        b'A' => None,
        _ => {
            let head = head - 1;
            if head < b'Z' {
                digits.push(last);
            } else {
                digits.pop();
            }
            Some(format!(
                "{}{}",
                head as char,
                String::from_utf8(digits).ok()?
            ))
        }
    }
}

/// A rank after `a` and before `b`; either side may be open.
pub fn between(a: Option<&str>, b: Option<&str>) -> Result<String> {
    for key in a.iter().chain(b.iter()) {
        validate(key)?;
    }
    match (a, b) {
        (None, None) => Ok("a0".into()),
        (None, Some(b)) => {
            let int = integer_part(b)?;
            if int == SMALLEST {
                return Ok(format!("{int}{}", midpoint("", Some(&b[int.len()..]))?));
            }
            if int < b {
                return Ok(int.to_owned());
            }
            decrement(int).context("rank out of range")
        }
        (Some(a), None) => {
            let int = integer_part(a)?;
            Ok(match increment(int) {
                Some(next) => next,
                None => format!("{int}{}", midpoint(&a[int.len()..], None)?),
            })
        }
        (Some(a), Some(b)) => {
            ensure!(a < b, "ranks out of order");
            let (ia, ib) = (integer_part(a)?, integer_part(b)?);
            if ia == ib {
                return Ok(format!(
                    "{ia}{}",
                    midpoint(&a[ia.len()..], Some(&b[ib.len()..]))?
                ));
            }
            let next = increment(ia).context("rank out of range")?;
            if next.as_str() < b {
                return Ok(next);
            }
            Ok(format!("{ia}{}", midpoint(&a[ia.len()..], None)?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_sort_between_their_neighbors() {
        let mut keys = vec![between(None, None).unwrap()];
        for _ in 0..200 {
            let last = keys.last().unwrap().clone();
            keys.push(between(Some(&last), None).unwrap());
        }
        assert!(keys.iter().all(|k| k.len() <= 4), "appending stays short");
        let (mut a, b) = (keys[0].clone(), keys[1].clone());
        for _ in 0..50 {
            let mid = between(Some(&a), Some(&b)).unwrap();
            assert!(a < mid && mid < b, "{a} < {mid} < {b}");
            a = mid;
        }
        let first = between(None, Some(&keys[0])).unwrap();
        assert!(first < keys[0]);
        assert!(keys.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn matches_the_web_package() {
        assert_eq!(between(None, None).unwrap(), "a0");
        assert_eq!(between(Some("a0"), None).unwrap(), "a1");
        assert_eq!(between(Some("az"), None).unwrap(), "b00");
        assert_eq!(between(None, Some("a0")).unwrap(), "Zz");
        assert_eq!(between(Some("a0"), Some("a1")).unwrap(), "a0V");
        assert_eq!(between(Some("a0V"), Some("a1")).unwrap(), "a0l");
        assert!(validate("a0").is_ok() && validate("a10").is_err() && validate("").is_err());
    }
}
