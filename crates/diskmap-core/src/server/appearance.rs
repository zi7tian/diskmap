//! 界面外观设置：主题、动画和窗口底色。主题的内容由界面定义，这里只核对格式并保存。
//!
//! 每次启动的端口都不同，浏览器的本地存储留不住这些设置，所以和语言一样写进 `settings.json`。

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::i18n;

/// 字段名和格式检查。
type Field = (&'static str, fn(&str) -> bool);

/// 可以保存的字段和格式。
const FIELDS: [Field; 3] = [
    ("theme", is_theme),
    ("motion", is_motion),
    ("background", is_color),
];

fn is_theme(value: &str) -> bool {
    (1..=32).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_motion(value: &str) -> bool {
    matches!(value, "auto" | "on" | "off")
}

fn is_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
}

/// 从请求里取出外观字段；格式不对时返回字段名。
pub(super) fn requested(body: &Value) -> Result<Vec<(&'static str, &str)>, &'static str> {
    FIELDS
        .iter()
        .filter_map(|&(key, valid)| {
            let value = body.get(key)?;
            Some(
                value
                    .as_str()
                    .filter(|value| valid(value))
                    .map(|value| (key, value))
                    .ok_or(key),
            )
        })
        .collect()
}

/// 已保存的外观设置；缺少或无效的字段省略。
pub(super) fn saved(path: &Path) -> Value {
    saved_in(&i18n::load_settings_at(path))
}

fn saved_in(settings: &Map<String, Value>) -> Value {
    let mut out = json!({});
    for (key, valid) in FIELDS {
        if let Some(value) = settings
            .get(key)
            .and_then(Value::as_str)
            .filter(|value| valid(value))
        {
            out[key] = json!(value);
        }
    }
    out
}

/// 窗口第一次显示时的底色，取上次使用的主题，避免浅色主题启动时闪黑。
pub fn window_background(settings: &Map<String, Value>) -> Option<(u8, u8, u8)> {
    let color = saved_in(settings);
    let hex = color["background"].as_str()?.get(1..)?;
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some(((value >> 16) as u8, (value >> 8) as u8, value as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_well_formed_values() {
        let body = json!({"theme": "sakura-2", "motion": "off", "background": "#0A1b2C", "x": 1});
        assert_eq!(
            requested(&body).unwrap(),
            [
                ("theme", "sakura-2"),
                ("motion", "off"),
                ("background", "#0A1b2C")
            ]
        );
        assert!(requested(&json!({})).unwrap().is_empty());
        for (key, value) in [
            ("theme", json!("")),
            ("theme", json!("a\"><script>")),
            ("theme", json!("x".repeat(33))),
            ("theme", json!(1)),
            ("motion", json!("fast")),
            ("background", json!("red")),
            ("background", json!("#12345")),
            ("background", json!("#12345g")),
            ("background", json!("#１２３")),
        ] {
            assert_eq!(requested(&json!({key: value})), Err(key));
        }
    }

    #[test]
    fn saved_values_are_checked_again() {
        let settings =
            json!({"theme": "ink", "motion": "??", "background": "#102030", "lang": "en"});
        let settings = settings.as_object().unwrap();
        assert_eq!(
            saved_in(settings),
            json!({"theme": "ink", "background": "#102030"})
        );
        assert_eq!(window_background(settings), Some((0x10, 0x20, 0x30)));
        assert_eq!(window_background(&Map::new()), None);
    }
}
