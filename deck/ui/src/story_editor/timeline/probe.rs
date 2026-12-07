use super::StoryLine;
use deck_kit::base::draw::Rect;
use serde_json::{json, Value};

impl StoryLine {
    pub fn probe(&self, area: Rect) -> Value {
        let rect = |r: Rect| [r.x, r.y, r.w, r.h];
        let (first, span) = self.line.visible_span();
        let media = self.line.media_grip_rects(&self.tokens, area);
        let playhead = self.line.playhead();
        json!({
            "controls": self.line.control_rects().into_iter().map(|(name, r)| (name, rect(r)))
                .collect::<std::collections::BTreeMap<_, _>>(),
            "ruler": rect(self.line.ruler_rect(&self.tokens, area)),
            "keyInput": self.line.key_input_rect(&self.tokens, area).map(rect),
            "keyPoints": self.line.key_points(&self.tokens, area),
            "view": [first, span],
            "mode": format!("{:?}", self.line.ruler_mode()),
            "bpm": self.line.bpm(),
            "playhead": playhead,
            "clips": self.line.clips().iter().zip(self.line.clip_rects(&self.tokens, area))
                .map(|(clip, r)| json!({ "id": clip.label, "start": clip.start, "end": clip.end, "rect": r.map(rect) }))
                .collect::<Vec<_>>(),
            "keys": self.curves.iter().enumerate().filter_map(|(i, row)| {
                let keys = self.line.key_row(i + 1)?;
                Some(json!({
                    "field": row.field, "valueUnit": row.distance.map(|_| "m"),
                    "header": self.line.key_header_rect(&self.tokens, area, i + 1).map(rect),
                    "picked": keys.picked(), "curve": keys.curve(), "base": keys.base(),
                    "marked": keys.curve().keys().iter().filter(|key| keys.style(key.id).marked).map(|key| key.id).collect::<Vec<_>>(),
                    "taken": keys.curve().keys().iter().filter(|key| keys.style(key.id).hollow).map(|key| key.id).collect::<Vec<_>>(),
                }))
            }).collect::<Vec<_>>(),
            "media": self.media.iter().zip(self.line.media_lanes()).zip(media).map(|((slot, lane), hit)| json!({
                "id": slot.id, "start": lane.start(), "source": lane.source_time(playhead),
                "grip": hit.map(rect), "waveform": lane.has_waveform(), "frame": lane.frame_at(playhead).map(|f| f.time),
            })).collect::<Vec<_>>(),
        })
    }
}
