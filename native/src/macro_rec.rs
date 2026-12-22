// 宏录制与回放引擎（支持记录文本输入、按键与菜单命令）

use crate::menu;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MacroOp {
    Char(String),
    Key(u32, bool, bool, bool), // (vk, ctrl, shift, alt)
    Command(usize),
}

#[derive(Default)]
pub struct MacroRecorder {
    pub recording: bool,
    ops: Vec<MacroOp>,
}

impl MacroRecorder {
    pub fn toggle_record(&mut self) -> bool {
        if self.recording {
            self.recording = false;
        } else {
            self.ops.clear();
            self.recording = true;
        }
        self.recording
    }

    pub fn record_char(&mut self, s: &str) {
        if self.recording && !s.is_empty() && self.ops.len() < 4096 {
            self.ops.push(MacroOp::Char(s.to_string()));
        }
    }

    pub fn record_key(&mut self, vk: u32, ctrl: bool, shift: bool, alt: bool) {
        if self.recording && self.ops.len() < 4096 {
            self.ops.push(MacroOp::Key(vk, ctrl, shift, alt));
        }
    }

    pub fn record_cmd(&mut self, cmd: usize) {
        if !self.recording || self.ops.len() >= 4096 {
            return;
        }
        // 避免录制宏控制命令自身导致递归回放
        if matches!(
            cmd,
            menu::ID_MACRO_RECORD | menu::ID_MACRO_PLAY | menu::ID_MACRO_REPEAT
        ) {
            return;
        }
        self.ops.push(MacroOp::Command(cmd));
    }

    pub fn ops(&self) -> &[MacroOp] {
        &self.ops
    }

    pub fn len(&self) -> usize {
        self.ops.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_records_and_skips_self() {
        let mut rec = MacroRecorder::default();
        assert!(rec.toggle_record());
        rec.record_char("a");
        rec.record_cmd(menu::ID_MACRO_PLAY);
        rec.record_cmd(menu::ID_EDIT_DUP_LINE);
        rec.record_key(0x0D, false, false, false);
        assert!(!rec.toggle_record());
        assert_eq!(rec.len(), 3);
        assert_eq!(rec.ops()[0], MacroOp::Char("a".into()));
        assert_eq!(rec.ops()[1], MacroOp::Command(menu::ID_EDIT_DUP_LINE));
        assert_eq!(rec.ops()[2], MacroOp::Key(0x0D, false, false, false));
    }
}
