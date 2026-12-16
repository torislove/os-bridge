use crate::ui::CardRect;
use uefi::boot::{self, SearchType};
use uefi::proto::console::pointer::{AbsolutePointer, Pointer};
use uefi::proto::console::text::{Key, ScanCode};
use uefi::runtime::{self, ResetType, VariableAttributes, VariableVendor};
use uefi::{cstr16, Identify, Status};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    None,
    MovePrev,
    MoveNext,
    Confirm,
    RebootToBios,
    HoverIndex(usize),
    ClickIndex(usize),
    PointerMoved,
}

/// Manages keyboard and mouse/touch pointer polling in UEFI boot services.
pub struct InputManager {
    pub pointer_pos: Option<(i32, i32)>,
    screen_w: i32,
    screen_h: i32,
    prev_left_down: bool,
}

impl InputManager {
    pub fn new(screen_w: usize, screen_h: usize) -> Self {
        Self {
            pointer_pos: None,
            screen_w: screen_w as i32,
            screen_h: screen_h as i32,
            prev_left_down: false,
        }
    }

    /// Polls keyboard and pointer devices without blocking.
    pub fn poll(&mut self, cards: &[CardRect]) -> UiAction {
        if let Some(key_action) = self.poll_keyboard() {
            return key_action;
        }
        self.poll_pointer(cards)
    }

    fn poll_keyboard(&self) -> Option<UiAction> {
        let key = uefi::system::with_stdin(|stdin| stdin.read_key().ok().flatten());
        let key = key?;

        match key {
            Key::Special(ScanCode::UP) | Key::Special(ScanCode::LEFT) => Some(UiAction::MovePrev),
            Key::Special(ScanCode::DOWN) | Key::Special(ScanCode::RIGHT) => {
                Some(UiAction::MoveNext)
            }
            Key::Special(ScanCode::ESCAPE) => Some(UiAction::RebootToBios),
            Key::Printable(ch) => {
                let c = char::from(ch);
                if c == '\r' || c == '\n' || c == ' ' {
                    Some(UiAction::Confirm)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn poll_pointer(&mut self, cards: &[CardRect]) -> UiAction {
        // 1. Try AbsolutePointer first (QEMU tablet / touchscreens)
        if let Ok(handles) = boot::locate_handle_buffer(SearchType::ByProtocol(&AbsolutePointer::GUID))
        {
            for &h in handles.iter() {
                if let Ok(mut abs_ptr) = boot::open_protocol_exclusive::<AbsolutePointer>(h) {
                    let mode = *abs_ptr.mode();
                    if let Ok(Some(state)) = abs_ptr.read_state() {
                        let span_x = (mode.absolute_max_x.saturating_sub(mode.absolute_min_x)).max(1) as i64;
                        let span_y = (mode.absolute_max_y.saturating_sub(mode.absolute_min_y)).max(1) as i64;
                        let rel_x = state.current_x.saturating_sub(mode.absolute_min_x) as i64;
                        let rel_y = state.current_y.saturating_sub(mode.absolute_min_y) as i64;

                        let px = ((rel_x * self.screen_w as i64) / span_x)
                            .clamp(0, (self.screen_w - 1).max(0) as i64) as i32;
                        let py = ((rel_y * self.screen_h as i64) / span_y)
                            .clamp(0, (self.screen_h - 1).max(0) as i64) as i32;

                        let moved = self.pointer_pos != Some((px, py));
                        self.pointer_pos = Some((px, py));
                        let left_down = (state.active_buttons & 0x1) != 0;
                        let clicked = left_down && !self.prev_left_down;
                        self.prev_left_down = left_down;

                        return self.hit_test(cards, px, py, clicked, moved);
                    }
                }
            }
        }

        // 2. Fallback to SimplePointer (relative mouse)
        if let Ok(handles) = boot::locate_handle_buffer(SearchType::ByProtocol(&Pointer::GUID)) {
            for &h in handles.iter() {
                if let Ok(mut ptr) = boot::open_protocol_exclusive::<Pointer>(h) {
                    if let Ok(Some(state)) = ptr.read_state() {
                        let (cur_x, cur_y) = self
                            .pointer_pos
                            .unwrap_or((self.screen_w / 2, self.screen_h / 2));
                        let dx = (state.relative_movement_x / 4).clamp(-64, 64);
                        let dy = (state.relative_movement_y / 4).clamp(-64, 64);
                        let px = (cur_x + dx).clamp(0, (self.screen_w - 1).max(0));
                        let py = (cur_y + dy).clamp(0, (self.screen_h - 1).max(0));

                        let moved = self.pointer_pos != Some((px, py));
                        self.pointer_pos = Some((px, py));
                        let left_down: bool = state.left_button.into();
                        let clicked = left_down && !self.prev_left_down;
                        self.prev_left_down = left_down;

                        return self.hit_test(cards, px, py, clicked, moved);
                    }
                }
            }
        }

        UiAction::None
    }

    fn hit_test(
        &self,
        cards: &[CardRect],
        px: i32,
        py: i32,
        clicked: bool,
        moved: bool,
    ) -> UiAction {
        for (idx, rect) in cards.iter().enumerate() {
            if rect.contains(px, py) {
                return if clicked {
                    UiAction::ClickIndex(idx)
                } else {
                    UiAction::HoverIndex(idx)
                };
            }
        }
        if moved {
            UiAction::PointerMoved
        } else {
            UiAction::None
        }
    }
}

/// Requests UEFI Firmware Setup UI (`EFI_OS_INDICATIONS_BOOT_TO_FW_UI`) and resets the machine.
pub fn reboot_to_bios() -> ! {
    const EFI_OS_INDICATIONS_BOOT_TO_FW_UI: u64 = 0x0000_0000_0000_0001;

    let mut buf = [0u8; 8];
    if let Ok((bytes, _)) = runtime::get_variable(
        cstr16!("OsIndicationsSupported"),
        &VariableVendor::GLOBAL_VARIABLE,
        &mut buf,
    ) {
        if bytes.len() == 8 {
            let supported = u64::from_le_bytes(buf);
            if (supported & EFI_OS_INDICATIONS_BOOT_TO_FW_UI) != 0 {
                let attrs = VariableAttributes::NON_VOLATILE
                    | VariableAttributes::BOOTSERVICE_ACCESS
                    | VariableAttributes::RUNTIME_ACCESS;
                let _ = runtime::set_variable(
                    cstr16!("OsIndications"),
                    &VariableVendor::GLOBAL_VARIABLE,
                    attrs,
                    &EFI_OS_INDICATIONS_BOOT_TO_FW_UI.to_le_bytes(),
                );
            }
        }
    }

    runtime::reset(ResetType::WARM, Status::SUCCESS, None);
    loop {
        boot::stall(core::time::Duration::from_millis(100));
    }
}
