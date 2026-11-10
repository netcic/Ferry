/// 与 .NET `Humanize.Size` 对齐的字节格式化。
pub fn size(bytes: i64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64 / 1024.0;
    let units = ["KB", "MB", "GB", "TB"];

    for (index, unit) in units.iter().enumerate() {
        if value < 1024.0 || index == units.len() - 1 {
            let rounded = (value * 10.0).round() / 10.0;
            if rounded.fract() == 0.0 {
                return format!("{rounded:.0} {unit}");
            }
            return format!("{rounded:.1} {unit}");
        }

        value /= 1024.0;
    }

    format!("{value:.1} TB")
}
