use super::overlays::Overlay;
use super::panes::export_menu::ExportMenu;
use super::{Action, App};
use std::path::PathBuf;

impl App {
    pub(super) fn open_export_menu(&mut self) {
        self.overlays
            .open(Overlay::ExportMenu(ExportMenu::starting_on(
                self.last_export_chosen,
            )));
    }

    pub(super) fn use_export_menu(&mut self, action: Action) {
        let Some(menu) = self.overlays.export_menu() else {
            return;
        };
        match action {
            Action::Move(direction) => menu.move_cursor(direction),
            Action::Cancel | Action::ExportMenu => self.overlays.close_export_menu(),
            Action::Confirm => {
                let export = menu.picked();
                self.choose_export(export);
            }
            export if ExportMenu::lists(export) => self.choose_export(export),
            _ => {}
        }
    }

    pub(super) fn export_target_name(&self, export: Action) -> Option<String> {
        let path = match export {
            Action::Pico8Export => PathBuf::from(&self.project.target_cart()?.path),
            Action::PicotronExport => PathBuf::from(&self.project.picotron_target()?.path),
            Action::C64Export => PathBuf::from(&self.project.c64_target()?.path),
            Action::NekomataExport => self.remembered_nekomata_folder()?,
            _ => return None,
        };
        let name = path.file_name().unwrap_or(path.as_os_str());
        Some(name.to_string_lossy().into_owned())
    }

    fn choose_export(&mut self, export: Action) {
        self.overlays.close_export_menu();
        self.last_export_chosen = Some(export);
        self.perform(export);
    }
}
