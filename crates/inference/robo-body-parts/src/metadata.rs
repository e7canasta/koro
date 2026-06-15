use std::path::Path;

use crate::types::BodyPartColor;

pub fn load_body_part_classes(path: impl AsRef<Path>) -> anyhow::Result<Vec<String>> {
    let content = std::fs::read_to_string(path.as_ref())?;
    let classes: Vec<String> = content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect();

    if classes.is_empty() {
        anyhow::bail!(
            "body-parts classes file is empty: {}",
            path.as_ref().display()
        );
    }

    Ok(classes)
}

pub fn load_body_part_colors(
    path: impl AsRef<Path>,
    class_count: usize,
) -> anyhow::Result<Vec<BodyPartColor>> {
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
                "invalid body-parts color at {}:{}",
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
        anyhow::bail!(
            "body-parts colors file is empty: {}",
            path.as_ref().display()
        );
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
            "invalid body-parts color channel at {}:{}: {}",
            path.display(),
            line_idx + 1,
            err
        )
    })
}

fn fallback_color(idx: usize) -> BodyPartColor {
    const PALETTE: [BodyPartColor; 12] = [
        [0, 0, 0, 255],
        [222, 184, 135, 255],
        [255, 205, 92, 255],
        [70, 160, 235, 255],
        [255, 112, 84, 255],
        [95, 201, 139, 255],
        [184, 126, 230, 255],
        [240, 132, 190, 255],
        [140, 190, 80, 255],
        [90, 190, 210, 255],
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
        std::fs::write(&path, "background\nface\nhand\n").unwrap();

        let classes = load_body_part_classes(&path).unwrap();
        assert_eq!(classes, vec!["background", "face", "hand"]);
    }

    #[test]
    fn loads_colors_and_fills_missing_entries() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("colors.txt");
        std::fs::write(&path, "0 0 0\n255, 128, 64, 200\n").unwrap();

        let colors = load_body_part_colors(&path, 3).unwrap();
        assert_eq!(colors[0], [0, 0, 0, 255]);
        assert_eq!(colors[1], [255, 128, 64, 200]);
        assert_eq!(colors.len(), 3);
    }
}
