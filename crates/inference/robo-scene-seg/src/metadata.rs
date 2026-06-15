use std::path::Path;

use crate::types::SceneSegColor;

pub fn load_scene_classes(path: impl AsRef<Path>) -> anyhow::Result<Vec<String>> {
    let content = std::fs::read_to_string(path.as_ref())?;
    let classes: Vec<String> = content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect();

    if classes.is_empty() {
        anyhow::bail!("scene classes file is empty: {}", path.as_ref().display());
    }

    Ok(classes)
}

pub fn load_scene_colors(
    path: impl AsRef<Path>,
    class_count: usize,
) -> anyhow::Result<Vec<SceneSegColor>> {
    let content = std::fs::read_to_string(path.as_ref())?;
    let mut colors = Vec::new();

    for (line_idx, line) in content.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line
            .split(|ch: char| ch.is_ascii_whitespace() || ch == ',')
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() < 3 || parts.len() > 4 {
            anyhow::bail!(
                "invalid scene color at {}:{}",
                path.as_ref().display(),
                line_idx + 1
            );
        }
        let r = parse_channel(parts[0], path.as_ref(), line_idx)?;
        let g = parse_channel(parts[1], path.as_ref(), line_idx)?;
        let b = parse_channel(parts[2], path.as_ref(), line_idx)?;
        let a = if parts.len() == 4 {
            parse_channel(parts[3], path.as_ref(), line_idx)?
        } else {
            255
        };
        colors.push([r, g, b, a]);
    }

    if colors.is_empty() {
        anyhow::bail!("scene colors file is empty: {}", path.as_ref().display());
    }

    while colors.len() < class_count {
        colors.push(fallback_color(colors.len()));
    }
    colors.truncate(class_count);

    Ok(colors)
}

fn parse_channel(value: &str, path: &Path, line_idx: usize) -> anyhow::Result<u8> {
    value.parse::<u8>().map_err(|err| {
        anyhow::anyhow!(
            "invalid scene color channel at {}:{}: {}",
            path.display(),
            line_idx + 1,
            err
        )
    })
}

fn fallback_color(idx: usize) -> SceneSegColor {
    const PALETTE: [SceneSegColor; 12] = [
        [0, 0, 0, 255],
        [84, 168, 255, 255],
        [92, 205, 120, 255],
        [255, 190, 80, 255],
        [255, 112, 112, 255],
        [180, 128, 255, 255],
        [96, 214, 214, 255],
        [230, 140, 210, 255],
        [180, 210, 80, 255],
        [120, 160, 220, 255],
        [230, 170, 70, 255],
        [170, 170, 170, 255],
    ];
    PALETTE[idx % PALETTE.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_classes_from_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("classes.txt");
        std::fs::write(&path, "other\nfloor\nchair\n").unwrap();

        let classes = load_scene_classes(&path).unwrap();
        assert_eq!(classes, vec!["other", "floor", "chair"]);
    }

    #[test]
    fn loads_colors_and_fills_missing_entries() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("colors.txt");
        std::fs::write(&path, "0 0 0\n255, 128, 64, 200\n").unwrap();

        let colors = load_scene_colors(&path, 3).unwrap();
        assert_eq!(colors[0], [0, 0, 0, 255]);
        assert_eq!(colors[1], [255, 128, 64, 200]);
        assert_eq!(colors.len(), 3);
    }
}
