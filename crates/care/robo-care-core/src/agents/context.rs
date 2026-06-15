use crate::traits::context::ContextGuardian;
use crate::types::{BedState, ContextHealth, RefreshRequest, RefreshType, ValidatedContext};

const BED_STALE_TTL_SECS: f64 = 300.0;

#[derive(Debug)]
pub struct FreshnessContextGuardian {
    bed_state: BedState,
    last_validated_at: Option<f64>,
}

impl FreshnessContextGuardian {
    pub fn new() -> Self {
        Self {
            bed_state: BedState::Unknown,
            last_validated_at: None,
        }
    }
}

impl Default for FreshnessContextGuardian {
    fn default() -> Self {
        Self::new()
    }
}

impl ContextGuardian for FreshnessContextGuardian {
    fn evaluate(&mut self, context: &ValidatedContext, now: f64) -> ContextHealth {
        let mut refresh_requests = Vec::new();
        let mut warnings = Vec::new();

        // Bed state evaluation
        self.bed_state = match &context.bed {
            None => {
                refresh_requests.push(RefreshRequest {
                    request_type: RefreshType::RefreshBedZone,
                    reason: "missing_bed_context".into(),
                    camera_id: String::new(),
                    created_at: now,
                });
                BedState::Unknown
            }
            Some(signal) => {
                if signal.stale {
                    refresh_requests.push(RefreshRequest {
                        request_type: RefreshType::RefreshBedZone,
                        reason: "stale_bed_context".into(),
                        camera_id: String::new(),
                        created_at: now,
                    });
                    BedState::Stale
                } else if signal.source == "manual_fallback" {
                    BedState::ManualFallback
                } else {
                    self.last_validated_at = Some(now);
                    BedState::Valid
                }
            }
        };

        // TTL check: if too long since last validation
        if self.bed_state == BedState::Valid {
            if let Some(last) = self.last_validated_at {
                if now - last > BED_STALE_TTL_SECS {
                    refresh_requests.push(RefreshRequest {
                        request_type: RefreshType::RefreshBedZone,
                        reason: "bed_ttl_expired".into(),
                        camera_id: String::new(),
                        created_at: now,
                    });
                    self.bed_state = BedState::Stale;
                }
            }
        }

        // Mobility aid evaluation
        if context.mobility_aids.is_empty() {
            refresh_requests.push(RefreshRequest {
                request_type: RefreshType::RefreshMobilityAids,
                reason: "missing_mobility_context".into(),
                camera_id: String::new(),
                created_at: now,
            });
            warnings.push("mobility_aids_missing".into());
        } else if context.mobility_aids.iter().any(|a| a.stale) {
            refresh_requests.push(RefreshRequest {
                request_type: RefreshType::RefreshMobilityAids,
                reason: "stale_mobility_context".into(),
                camera_id: String::new(),
                created_at: now,
            });
            warnings.push("mobility_aids_stale".into());
        }

        ContextHealth {
            bed_state: self.bed_state,
            refresh_requests,
            warnings,
        }
    }

    fn bed_state(&self) -> BedState {
        self.bed_state
    }

    fn request_refresh(&mut self, entity: &str, now: f64) {
        self.last_validated_at = Some(now);
        if entity == "bed" {
            self.bed_state = BedState::Valid;
        }
    }
}
