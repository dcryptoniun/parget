//! Stateful Widget Studio editor controller with Undo/Redo, presets, duplicate, delete, and Z-order.

use crate::{MeterKind, SkinLayout, WidgetInstance};
use data_engine::MeasureKind;
use parget_core::SurfaceMaterial;

/// Preset widget templates offered in the Widget Studio "+ Add Widget" menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetPreset {
    /// Clock & uptime card.
    Clock,
    /// CPU arc gauge + RAM bar + rolling histogram.
    SystemVitals,
    /// 24-band audio FFT spectrum bars.
    AudioSpectrum,
    /// Network up/down readout.
    NetworkSpeed,
    /// Battery & formula card.
    BatteryCard,
}

/// Manages editing history (Undo/Redo) and mutations for a [`SkinLayout`].
#[derive(Debug, Clone)]
pub struct WidgetStudio {
    /// Active mutable skin layout.
    pub layout: SkinLayout,
    undo_stack: Vec<SkinLayout>,
    redo_stack: Vec<SkinLayout>,
    max_history: usize,
    next_id_seq: u32,
}

impl WidgetStudio {
    /// Creates a studio editor initialized with `layout`.
    #[must_use]
    pub fn new(layout: SkinLayout) -> Self {
        Self {
            layout,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: 40,
            next_id_seq: 1,
        }
    }

    fn checkpoint(&mut self) {
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.layout.clone());
        self.redo_stack.clear();
    }

    /// True if Undo is available.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// True if Redo is available.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Reverts to previous layout snapshot.
    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.layout.clone());
            self.layout = prev;
            true
        } else {
            false
        }
    }

    /// Re-applies an undone layout snapshot.
    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.layout.clone());
            self.layout = next;
            true
        } else {
            false
        }
    }

    /// Adds a preset widget and returns its generated ID.
    pub fn add_preset(&mut self, preset: WidgetPreset) -> String {
        self.checkpoint();
        let seq = self.next_id_seq;
        self.next_id_seq += 1;
        let offset = ((seq % 6) as f32) * 24.0;
        let widget = match preset {
            WidgetPreset::Clock => WidgetInstance {
                id: format!("clock-{seq}"),
                title: "Clock".to_string(),
                x: 48.0 + offset,
                y: 48.0 + offset,
                width: 220.0,
                height: 112.0,
                material: SurfaceMaterial::Acrylic,
                opacity: 0.96,
                locked: false,
                visible: true,
                meters: vec![
                    MeterKind::Text {
                        prefix: String::new(),
                        measure: MeasureKind::Clock {
                            format: "%H:%M".to_string(),
                        },
                        font_size: 38.0,
                    },
                    MeterKind::Text {
                        prefix: "UPTIME ".to_string(),
                        measure: MeasureKind::Uptime,
                        font_size: 11.5,
                    },
                ],
            },
            WidgetPreset::SystemVitals => WidgetInstance {
                id: format!("vitals-{seq}"),
                title: "System Vitals".to_string(),
                x: 48.0 + offset,
                y: 168.0 + offset,
                width: 240.0,
                height: 184.0,
                material: SurfaceMaterial::Mica,
                opacity: 0.94,
                locked: false,
                visible: true,
                meters: vec![
                    MeterKind::ArcGauge {
                        label: "CPU".to_string(),
                        measure: MeasureKind::Cpu,
                        accent_hex: "#38BDF8".to_string(),
                    },
                    MeterKind::BarGraph {
                        label: "RAM".to_string(),
                        measure: MeasureKind::Memory,
                        accent_hex: "#818CF8".to_string(),
                    },
                    MeterKind::Histogram {
                        series: "cpu".to_string(),
                        accent_hex: "#38BDF8".to_string(),
                    },
                ],
            },
            WidgetPreset::AudioSpectrum => WidgetInstance {
                id: format!("fft-{seq}"),
                title: "Audio Spectrum".to_string(),
                x: 288.0 + offset,
                y: 48.0 + offset,
                width: 256.0,
                height: 128.0,
                material: SurfaceMaterial::Acrylic,
                opacity: 0.92,
                locked: false,
                visible: true,
                meters: vec![MeterKind::AudioBars {
                    band_count: 24,
                    accent_hex: "#52B6E8".to_string(),
                }],
            },
            WidgetPreset::NetworkSpeed => WidgetInstance {
                id: format!("net-{seq}"),
                title: "Network".to_string(),
                x: 288.0 + offset,
                y: 192.0 + offset,
                width: 224.0,
                height: 112.0,
                material: SurfaceMaterial::Blur,
                opacity: 0.94,
                locked: false,
                visible: true,
                meters: vec![
                    MeterKind::Text {
                        prefix: "↓ ".to_string(),
                        measure: MeasureKind::NetDown,
                        font_size: 15.0,
                    },
                    MeterKind::Text {
                        prefix: "↑ ".to_string(),
                        measure: MeasureKind::NetUp,
                        font_size: 15.0,
                    },
                ],
            },
            WidgetPreset::BatteryCard => WidgetInstance {
                id: format!("bat-{seq}"),
                title: "Power".to_string(),
                x: 128.0 + offset,
                y: 128.0 + offset,
                width: 200.0,
                height: 96.0,
                material: SurfaceMaterial::Solid,
                opacity: 0.98,
                locked: false,
                visible: true,
                meters: vec![MeterKind::BarGraph {
                    label: "Battery".to_string(),
                    measure: MeasureKind::Battery,
                    accent_hex: "#4CC38A".to_string(),
                }],
            },
        };
        let id = widget.id.clone();
        self.layout.widgets.push(widget);
        id
    }

    /// Duplicates an existing widget slightly offset and returns the new ID.
    pub fn duplicate(&mut self, widget_id: &str) -> Option<String> {
        let mut cloned = self
            .layout
            .widgets
            .iter()
            .find(|w| w.id == widget_id)?
            .clone();
        self.checkpoint();
        let seq = self.next_id_seq;
        self.next_id_seq += 1;
        cloned.id = format!("{}-copy-{seq}", cloned.id);
        cloned.x += 24.0;
        cloned.y += 24.0;
        let id = cloned.id.clone();
        self.layout.widgets.push(cloned);
        Some(id)
    }

    /// Deletes a widget by ID.
    pub fn delete(&mut self, widget_id: &str) -> bool {
        let before = self.layout.widgets.len();
        if !self.layout.widgets.iter().any(|w| w.id == widget_id) {
            return false;
        }
        self.checkpoint();
        self.layout.widgets.retain(|w| w.id != widget_id);
        self.layout.widgets.len() < before
    }

    /// Moves a widget one step toward the front of Z-order.
    pub fn bring_forward(&mut self, widget_id: &str) {
        if let Some(idx) = self.layout.widgets.iter().position(|w| w.id == widget_id)
            && idx + 1 < self.layout.widgets.len()
        {
            self.checkpoint();
            self.layout.widgets.swap(idx, idx + 1);
        }
    }

    /// Moves a widget one step toward the back of Z-order.
    pub fn send_backward(&mut self, widget_id: &str) {
        if let Some(idx) = self.layout.widgets.iter().position(|w| w.id == widget_id)
            && idx > 0
        {
            self.checkpoint();
            self.layout.widgets.swap(idx, idx - 1);
        }
    }

    /// Toggles lock-in-place click-through flag.
    pub fn toggle_lock(&mut self, widget_id: &str) {
        if self.layout.widgets.iter().any(|w| w.id == widget_id) {
            self.checkpoint();
            if let Some(w) = self.layout.widgets.iter_mut().find(|w| w.id == widget_id) {
                w.locked = !w.locked;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_add_duplicate_delete_and_undo_redo() {
        let mut studio = WidgetStudio::new(SkinLayout::core_system_pulse());
        let initial = studio.layout.widgets.len();
        let net_id = studio.add_preset(WidgetPreset::NetworkSpeed);
        assert_eq!(studio.layout.widgets.len(), initial + 1);
        let dup_id = studio.duplicate(&net_id).expect("dup");
        assert_eq!(studio.layout.widgets.len(), initial + 2);
        assert!(studio.delete(&dup_id));
        assert_eq!(studio.layout.widgets.len(), initial + 1);
        assert!(studio.undo());
        assert_eq!(studio.layout.widgets.len(), initial + 2);
        assert!(studio.redo());
        assert_eq!(studio.layout.widgets.len(), initial + 1);
    }
}
