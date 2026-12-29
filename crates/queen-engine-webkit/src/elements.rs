// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Finding elements and their positions. The work is done by `agent.js`.

use queen_engine::{
    ElementInfo, ElementRef, EngineError, FrameId, PageId, Rect, Result, Untrusted,
};
use serde_json::Value;

pub fn find_script(selector: &str, max: u32) -> String {
    // A JSON string is also a valid JavaScript string, so the selector cannot end it.
    format!("return __queen.find({}, {max});", Value::from(selector))
}

pub fn parse_found(page: PageId, frame: FrameId, json: &str) -> Result<Vec<ElementInfo>> {
    let value = parse(json)?;
    if value["bad"] == true {
        return Err(EngineError::InvalidArgument("not a valid selector".into()));
    }
    let list = value["found"].as_array().ok_or_else(unexpected)?;
    list.iter().map(|item| element(page, frame, item)).collect()
}

/// `None` means that the script found no element.
pub fn parse_one(page: PageId, frame: FrameId, json: &str) -> Result<Option<ElementInfo>> {
    match parse(json)? {
        Value::Null => Ok(None),
        value => element(page, frame, &value).map(Some),
    }
}

fn parse(json: &str) -> Result<Value> {
    serde_json::from_str(json).map_err(|_| unexpected())
}

fn unexpected() -> EngineError {
    EngineError::Engine("unexpected element data".into())
}

fn element(page: PageId, frame: FrameId, value: &Value) -> Result<ElementInfo> {
    let number = |key: &str| value[key].as_f64().ok_or_else(unexpected);
    let text = |key: &str| Untrusted::new(value[key].as_str().unwrap_or_default().to_owned());
    Ok(ElementInfo {
        element: ElementRef {
            page,
            frame,
            number: value["number"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(unexpected)?,
        },
        tag: text("tag"),
        text: text("text"),
        rect: Rect {
            x: number("x")?,
            y: number("y")?,
            width: number("width")?,
            height: number("height")?,
        },
        visible: value["visible"] == true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selector_cannot_leave_its_string() {
        let script = find_script("a\"); alert(1); (\"\n", 5);
        assert_eq!(script, "return __queen.find(\"a\\\"); alert(1); (\\\"\\n\", 5);");
    }

    #[test]
    fn odd_data_is_an_error_not_a_panic() {
        let (page, frame) = (PageId::from_raw(1), FrameId::from_raw(1));
        for json in ["", "[]", "{}", "{\"found\":[{}]}", "{\"found\":[{\"number\":-1}]}"] {
            assert!(parse_found(page, frame, json).is_err(), "{json}");
        }
        assert!(matches!(parse_one(page, frame, "null"), Ok(None)));
    }
}
