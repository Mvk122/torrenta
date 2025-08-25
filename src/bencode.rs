use std::error::Error;
use std::fmt;
use std::fmt::{Display, Formatter};
use std::string::String;

#[derive(Debug, Eq, PartialEq)]
pub enum BEncodeResult {
    BEncodeInteger(i64),
    BEncodeString(String),
    BEncodeList(Vec<BEncodeResult>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BEncodeDecodeError {
    Other(String),
    IntegerParsingError(String),
    StringParsingError(String),
}

impl Display for BEncodeDecodeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            BEncodeDecodeError::Other(msg) => write!(f, "{}", msg),
            BEncodeDecodeError::IntegerParsingError(msg) => write!(f, "{}", msg),
            BEncodeDecodeError::StringParsingError(msg) => write!(f, "{}", msg),
        }
    }
}

impl Error for BEncodeDecodeError {}

pub fn decode_bencode(input: &[u8]) -> Result<BEncodeResult, BEncodeDecodeError> {
    if input.starts_with(&[b'i']) && input.ends_with(&[b'e']) {
        return decode_bencode(&input);
    }
    if input.starts_with(&[b'l']) && input.ends_with(&[b'e']) {
        return decode_bencode_list(&input);
    }
    if input.starts_with(&[b'd']) && input.ends_with(&[b'e']) {
        unimplemented!();
    }
    decode_bencode_string(&input)
}

fn decode_bencode_list(input: &[u8]) -> Result<BEncodeResult, BEncodeDecodeError> {
    if !input.starts_with(&[b'l']) || !input.ends_with(&[b'e']) {
        return Err(BEncodeDecodeError::Other("Invalid list format".to_string()));
    }

    let mut list = Vec::new();
    let mut i = 1;

    while i < input.len() - 1 {
        let remaining = &input[i..];

        if remaining[0] == b'i' {
            let end_pos = remaining.iter().position(|&b| b == b'e').ok_or_else(|| {
                BEncodeDecodeError::Other("Unterminated integer in list".to_string())
            })?;
            let int_data = &remaining[..=end_pos];
            let decoded = decode_bencode_int(int_data)?;
            list.push(decoded);
            i += end_pos + 1;
        } else if remaining[0] == b'l' {
            let mut depth = 0;
            let mut end_pos = 0;
            for (pos, &byte) in remaining.iter().enumerate() {
                if byte == b'l' {
                    depth += 1;
                } else if byte == b'e' {
                    depth -= 1;
                    if depth == 0 {
                        end_pos = pos;
                        break;
                    }
                }
            }
            if depth != 0 {
                return Err(BEncodeDecodeError::Other(
                    "Unterminated list in list".to_string(),
                ));
            }
            let list_data = &remaining[..=end_pos];
            let decoded = decode_bencode_list(list_data)?;
            list.push(decoded);
            i += end_pos + 1;
        } else if remaining[0].is_ascii_digit() {
            let colon_pos = remaining.iter().position(|&b| b == b':').ok_or_else(|| {
                BEncodeDecodeError::StringParsingError("No colon found in string".to_string())
            })?;
            let length_str = std::str::from_utf8(&remaining[..colon_pos])
                .map_err(|e| BEncodeDecodeError::StringParsingError(e.to_string()))?;
            let length = length_str
                .parse::<usize>()
                .map_err(|e| BEncodeDecodeError::StringParsingError(e.to_string()))?;
            let string_data = &remaining[..colon_pos + 1 + length];
            let decoded = decode_bencode_string(string_data)?;
            list.push(decoded);
            i += colon_pos + 1 + length;
        } else {
            return Err(BEncodeDecodeError::Other(format!(
                "Unexpected character in list: {}",
                remaining[0] as char
            )));
        }
    }

    Ok(BEncodeResult::BEncodeList(list))
}

fn decode_bencode_string(input: &[u8]) -> Result<BEncodeResult, BEncodeDecodeError> {
    let sliced = input.split(|&b| b == b':').nth(1);
    match sliced {
        Some(x) => Ok(BEncodeResult::BEncodeString(
            String::from_utf8(Vec::from(x))
                .map_err(|e| BEncodeDecodeError::StringParsingError(e.to_string()))?,
        )),
        None => Err(BEncodeDecodeError::StringParsingError(String::from(
            "Input string did not contain data after colon or did not contain colon",
        ))),
    }
}

fn decode_bencode_int(input: &[u8]) -> Result<BEncodeResult, BEncodeDecodeError> {
    let sliced = &input.get(1..input.len() - 1);
    match sliced {
        Some(slice) => {
            let int_str = std::str::from_utf8(slice)
                .map_err(|e| BEncodeDecodeError::IntegerParsingError(e.to_string()))?;
            let parsed_int = int_str
                .parse::<i64>()
                .map_err(|e| BEncodeDecodeError::IntegerParsingError(e.to_string()))?;
            Ok(BEncodeResult::BEncodeInteger(parsed_int))
        }
        None => Err(BEncodeDecodeError::IntegerParsingError(
            "Invalid slice range".to_string(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bencode::BEncodeResult::{BEncodeInteger, BEncodeList, BEncodeString};

    fn decode_bencode_string_helper(bencode: &[u8], expected: String) {
        let result = decode_bencode_string(bencode).unwrap();
        if let BEncodeResult::BEncodeString(s) = result {
            assert_eq!(s, expected);
        }
    }

    fn decode_bencode_int_helper(bencode: &[u8], expected: i64) {
        let result = decode_bencode_int(bencode).unwrap();
        if let BEncodeResult::BEncodeInteger(s) = result {
            assert_eq!(s, expected);
        }
    }

    #[test]
    fn test_decode_bencode_string() {
        decode_bencode_string_helper("4:spam".as_bytes(), "spam".to_string())
    }

    #[test]
    fn test_decode_bencode_int_zero() {
        decode_bencode_int_helper("i0e".as_bytes(), 0)
    }

    #[test]
    fn test_decode_bencode_int_positive() {
        decode_bencode_int_helper("i42e".as_bytes(), 42)
    }

    #[test]
    fn test_decode_bencode_int_negative() {
        decode_bencode_int_helper("i-42e".as_bytes(), -42)
    }

    #[test]
    fn test_decode_bencode_list_flat() {
        let result = decode_bencode_list("l7:bencodei-20ee".as_bytes());
        let thing = BEncodeList(vec![
            BEncodeString("bencode".to_string()),
            BEncodeInteger(-20),
        ]);
        assert_eq!(result, Ok(thing));
    }
}
