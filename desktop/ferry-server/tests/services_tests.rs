use std::time::Duration;

use ferry_server::humanize;
use ferry_server::mime;
use ferry_server::rate_limiter::RateLimiter;

#[test]
fn rate_limiter_allows_within_limit() {
    let limiter = RateLimiter::new();
    for index in 0..3 {
        assert!(limiter.try_acquire("key", 3, Duration::from_secs(60)), "{index}");
    }
}

#[test]
fn rate_limiter_blocks_over_limit() {
    let limiter = RateLimiter::new();
    for _ in 0..2 {
        assert!(limiter.try_acquire("key", 2, Duration::from_secs(60)));
    }
    assert!(!limiter.try_acquire("key", 2, Duration::from_secs(60)));
}

#[test]
fn rate_limiter_isolated_by_key() {
    let limiter = RateLimiter::new();
    for _ in 0..2 {
        assert!(limiter.try_acquire("a", 2, Duration::from_secs(60)));
    }
    assert!(!limiter.try_acquire("a", 2, Duration::from_secs(60)));
    assert!(limiter.try_acquire("b", 2, Duration::from_secs(60)));
}

#[test]
fn rate_limiter_non_positive_limit_always_allows() {
    let limiter = RateLimiter::new();
    for _ in 0..100 {
        assert!(limiter.try_acquire("ip", 0, Duration::from_secs(60)));
    }
}

#[test]
fn rate_limiter_window_resets() {
    let limiter = RateLimiter::new();
    assert!(limiter.try_acquire("key", 1, Duration::from_millis(50)));
    assert!(!limiter.try_acquire("key", 1, Duration::from_millis(50)));

    std::thread::sleep(Duration::from_millis(120));
    assert!(limiter.try_acquire("key", 1, Duration::from_millis(50)));
}

#[test]
fn humanize_bytes() {
    assert_eq!("0 B", humanize::size(0));
    assert_eq!("512 B", humanize::size(512));
    assert_eq!("1023 B", humanize::size(1023));
}

#[test]
fn humanize_kilobytes() {
    assert_eq!("1 KB", humanize::size(1024));
    assert_eq!("1.5 KB", humanize::size(1536));
    assert_eq!("2 KB", humanize::size(2048));
}

#[test]
fn humanize_megabytes() {
    assert_eq!("1 MB", humanize::size(1024 * 1024));
    assert_eq!("2.5 MB", humanize::size(2_621_440));
}

#[test]
fn humanize_gigabytes() {
    assert_eq!("1 GB", humanize::size(1024 * 1024 * 1024));
    assert_eq!(
        "3.2 GB",
        humanize::size((3.2 * 1024.0 * 1024.0 * 1024.0) as i64)
    );
}

#[test]
fn humanize_terabytes() {
    assert_eq!("1 TB", humanize::size(1024_i64 * 1024 * 1024 * 1024));
}

#[test]
fn humanize_negative_treated_as_bytes() {
    assert_eq!("-1 B", humanize::size(-1));
}

#[test]
fn humanize_rounds_to_one_decimal() {
    assert_eq!("1.2 KB", humanize::size(1229));
    assert_eq!("1.3 KB", humanize::size(1280));
}

#[test]
fn humanize_truncates_to_largest_unit() {
    let value = 1024_i64 * 1024 * 1024 * 1024 * 1024;
    assert_eq!("1024 TB", humanize::size(value));
}

#[test]
fn mime_common_types() {
    assert_eq!("text/plain", mime::for_name("note.txt"));
    assert_eq!("application/pdf", mime::for_name("doc.PDF"));
    assert_eq!("image/png", mime::for_name("pic.png"));
}

#[test]
fn mime_unknown_falls_back_to_octet_stream() {
    assert_eq!("application/octet-stream", mime::for_name("data.unknownext"));
}

#[test]
fn mime_case_insensitive_extension() {
    assert_eq!("image/jpeg", mime::for_name("photo.JPG"));
}

#[test]
fn mime_without_extension() {
    assert_eq!("application/octet-stream", mime::for_name("README"));
}

#[test]
fn preview_allows_pdf() {
    assert_eq!("application/pdf", mime::for_preview("application/pdf"));
}

#[test]
fn preview_allows_images_except_svg() {
    assert_eq!("image/png", mime::for_preview("image/png"));
    assert_eq!("", mime::for_preview("image/svg+xml"));
}

#[test]
fn preview_allows_audio_and_video() {
    assert_eq!("audio/mpeg", mime::for_preview("audio/mpeg"));
    assert_eq!("video/mp4", mime::for_preview("video/mp4"));
}

#[test]
fn preview_allows_plain_text_with_charset() {
    assert_eq!("text/plain; charset=utf-8", mime::for_preview("text/plain"));
}

#[test]
fn preview_rejects_svg() {
    assert_eq!("", mime::for_preview("image/svg+xml"));
}

#[test]
fn preview_rejects_html_and_scripts() {
    assert_eq!("", mime::for_preview("text/html"));
    assert_eq!("", mime::for_preview("text/javascript"));
}

#[test]
fn preview_rejects_unknown() {
    assert_eq!("", mime::for_preview("application/octet-stream"));
}

#[test]
fn download_keeps_safe_types() {
    assert_eq!("image/png", mime::for_download("image/png"));
    assert_eq!("application/pdf", mime::for_download("application/pdf"));
}

#[test]
fn download_downgrades_html_and_svg() {
    assert_eq!(
        "application/octet-stream",
        mime::for_download("text/html")
    );
    assert_eq!(
        "application/octet-stream",
        mime::for_download("image/svg+xml")
    );
}

#[test]
fn download_dowgrades_xml() {
    assert_eq!(
        "application/octet-stream",
        mime::for_download("application/xml")
    );
}
