//! Nguồn asset: icon của materiant + icon thùng rác (cùng hình với fastcast).

use std::borrow::Cow;

use materiant::gpui_kit::{AssetSource, Result, SharedString};
use materiant::icon::IconSource;

const TRASH: &str = "icons/tft-trash.svg";

pub fn trash_icon() -> IconSource {
    IconSource::Asset(TRASH.into())
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == TRASH {
            return Ok(Some(Cow::Borrowed(include_bytes!("../assets/icons/tft-trash.svg"))));
        }
        materiant::icon::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        materiant::icon::Assets.list(path)
    }
}
