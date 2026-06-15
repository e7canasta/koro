use std::fs;
use std::path::PathBuf;

use anyhow::Result;
use gpui::{AssetSource, SharedString};

pub struct FileAssetSource {
    pub base: PathBuf,
}

impl FileAssetSource {
    pub fn new(base: impl Into<PathBuf>) -> Self {
        Self { base: base.into() }
    }
}

impl AssetSource for FileAssetSource {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        fs::read(self.base.join(path))
            .map(|data| Some(std::borrow::Cow::Owned(data)))
            .map_err(Into::into)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        fs::read_dir(self.base.join(path))
            .map(|entries| {
                entries
                    .filter_map(|entry| {
                        entry
                            .ok()
                            .map(|e| SharedString::from(e.file_name().to_string_lossy().as_ref()))
                    })
                    .collect()
            })
            .map_err(Into::into)
    }
}
