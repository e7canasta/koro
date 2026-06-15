pub use robo_config::*;

mod gpui_ext;
pub use gpui_ext::*;

#[cfg(test)]
mod tests {
    use super::*;
    use robo_config::StreamKind;

    #[test]
    fn missing_uri_env_marks_stream_as_missing_without_secret() {
        let stream = StreamSourceConfig {
            id: "cam".into(),
            label: "Camera".into(),
            kind: StreamKind::Rtsp,
            uri: None,
            uri_env: Some("ROBO_TEST_MISSING_RTSP_URI".into()),
            enabled: true,
            preview_fps: Some(3.0),
            decode_width: None,
            decode_height: None,
            tags: Vec::new(),
            overlay_enabled: false,
            grid: None,
        };

        let resolved = stream.resolved(Some("cam"), &[]);
        assert_eq!(resolved.status, StreamStatus::Missing);
        assert!(
            resolved
                .redacted_detail
                .contains("$ROBO_TEST_MISSING_RTSP_URI missing")
        );
        assert!(resolved.resolved_uri.is_none());
    }
}
