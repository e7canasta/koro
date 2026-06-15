use robo_contracts::{
    ContractError, DetectionSet, GeometryCommand, GeometryEvaluation, GeometryRule, ImagePoint,
    Revision, RuleHit, RuleId, RuleSet, StreamId,
};

#[derive(Debug, Clone)]
pub struct GeometryEngine {
    stream_id: StreamId,
    rules: RuleSet,
}

impl GeometryEngine {
    pub fn new(stream_id: StreamId) -> Self {
        Self {
            stream_id,
            rules: RuleSet::empty(stream_id),
        }
    }

    pub fn rules(&self) -> &RuleSet {
        &self.rules
    }

    pub fn apply(&mut self, command: GeometryCommand) -> Result<Revision, ContractError> {
        match command {
            GeometryCommand::SetRuleSet(mut rules) => {
                if rules.stream_id != self.stream_id {
                    return Err(ContractError::InvalidCommand(
                        "rule set stream does not match geometry engine".into(),
                    ));
                }
                rules.revision = self.rules.revision.next();
                self.rules = rules;
            }
            GeometryCommand::UpsertRule { stream_id, rule } => {
                self.ensure_stream(stream_id)?;
                let id = rule.id();
                if let Some(existing) = self.rules.rules.iter_mut().find(|r| r.id() == id) {
                    *existing = rule;
                } else {
                    self.rules.rules.push(rule);
                }
                self.rules.revision = self.rules.revision.next();
            }
            GeometryCommand::DeleteRule { stream_id, rule_id } => {
                self.ensure_stream(stream_id)?;
                let before = self.rules.rules.len();
                self.rules.rules.retain(|rule| rule.id() != rule_id);
                if before == self.rules.rules.len() {
                    return Err(ContractError::NotFound(format!("rule {rule_id:?}")));
                }
                self.rules.revision = self.rules.revision.next();
            }
            GeometryCommand::MoveVertex {
                stream_id,
                rule_id,
                vertex_index,
                point,
            } => {
                self.ensure_stream(stream_id)?;
                self.move_vertex(rule_id, vertex_index, point)?;
                self.rules.revision = self.rules.revision.next();
            }
            GeometryCommand::CommitDraft { stream_id } => {
                self.ensure_stream(stream_id)?;
                self.rules.revision = self.rules.revision.next();
            }
        }

        Ok(self.rules.revision)
    }

    pub fn evaluate(&self, detections: &DetectionSet) -> GeometryEvaluation {
        let mut hits = Vec::new();

        for detection in &detections.detections {
            let center = ImagePoint {
                x: (detection.bbox.min.x + detection.bbox.max.x) * 0.5,
                y: (detection.bbox.min.y + detection.bbox.max.y) * 0.5,
            };

            for rule in self.rules.rules.iter().filter(|rule| rule.enabled()) {
                if let GeometryRule::Zone(zone) = rule {
                    if point_in_polygon(center, &zone.vertices) {
                        hits.push(RuleHit {
                            rule_id: zone.id,
                            subject: detection.class_label.clone(),
                            confidence: detection.confidence,
                        });
                    }
                }
            }
        }

        GeometryEvaluation {
            stream_id: detections.stream_id,
            frame_id: detections.frame_id,
            rule_revision: self.rules.revision,
            hits,
        }
    }

    fn move_vertex(
        &mut self,
        rule_id: RuleId,
        vertex_index: usize,
        point: ImagePoint,
    ) -> Result<(), ContractError> {
        let Some(rule) = self
            .rules
            .rules
            .iter_mut()
            .find(|rule| rule.id() == rule_id)
        else {
            return Err(ContractError::NotFound(format!("rule {rule_id:?}")));
        };

        match rule {
            GeometryRule::Zone(zone) => {
                let Some(vertex) = zone.vertices.get_mut(vertex_index) else {
                    return Err(ContractError::InvalidCommand(format!(
                        "zone vertex index {vertex_index} is out of bounds"
                    )));
                };
                *vertex = point.clamp01();
            }
            GeometryRule::Tripwire(line) => match vertex_index {
                0 => line.a = point.clamp01(),
                1 => line.b = point.clamp01(),
                _ => {
                    return Err(ContractError::InvalidCommand(format!(
                        "tripwire vertex index {vertex_index} is out of bounds"
                    )));
                }
            },
        }

        Ok(())
    }

    fn ensure_stream(&self, stream_id: StreamId) -> Result<(), ContractError> {
        if stream_id == self.stream_id {
            Ok(())
        } else {
            Err(ContractError::InvalidCommand(
                "geometry command stream does not match engine".into(),
            ))
        }
    }
}

pub fn point_in_polygon(point: ImagePoint, polygon: &[ImagePoint]) -> bool {
    if polygon.len() < 3 {
        return false;
    }

    let mut inside = false;
    let mut j = polygon.len() - 1;

    for i in 0..polygon.len() {
        let a = polygon[i];
        let b = polygon[j];
        let crosses = (a.y > point.y) != (b.y > point.y);
        if crosses {
            let denominator = b.y - a.y;
            if denominator.abs() <= f32::EPSILON {
                j = i;
                continue;
            }
            let x_intersection = (b.x - a.x) * (point.y - a.y) / denominator + a.x;
            if point.x < x_intersection {
                inside = !inside;
            }
        }
        j = i;
    }

    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_in_polygon_detects_inside_points() {
        let polygon = vec![
            ImagePoint { x: 0.1, y: 0.1 },
            ImagePoint { x: 0.9, y: 0.1 },
            ImagePoint { x: 0.9, y: 0.9 },
            ImagePoint { x: 0.1, y: 0.9 },
        ];

        assert!(point_in_polygon(ImagePoint { x: 0.5, y: 0.5 }, &polygon));
        assert!(!point_in_polygon(ImagePoint { x: 0.95, y: 0.5 }, &polygon));
    }
}
