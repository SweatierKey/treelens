mod de;
mod en;
mod es;
mod fr;
mod it;
mod nl;
mod pl;
mod pt;

use crate::core::model::FileCategory;

/// Supported UI languages — switchable live at runtime without restarting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Language {
    #[default]
    En,
    It,
    Es,
    Fr,
    De,
    Pt,
    Nl,
    Pl,
}

impl Language {
    pub const ALL: [Language; 8] = [
        Language::En,
        Language::It,
        Language::Es,
        Language::Fr,
        Language::De,
        Language::Pt,
        Language::Nl,
        Language::Pl,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::It => "it",
            Language::Es => "es",
            Language::Fr => "fr",
            Language::De => "de",
            Language::Pt => "pt",
            Language::Nl => "nl",
            Language::Pl => "pl",
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Language::En => "English",
            Language::It => "Italiano",
            Language::Es => "Español",
            Language::Fr => "Français",
            Language::De => "Deutsch",
            Language::Pt => "Português",
            Language::Nl => "Nederlands",
            Language::Pl => "Polski",
        }
    }

    pub fn from_code(raw: &str) -> Option<Self> {
        let prefix = raw
            .trim()
            .to_ascii_lowercase()
            .split(['-', '_', '.'])
            .next()
            .unwrap_or("")
            .to_string();
        match prefix.as_str() {
            "en" => Some(Language::En),
            "it" => Some(Language::It),
            "es" => Some(Language::Es),
            "fr" => Some(Language::Fr),
            "de" => Some(Language::De),
            "pt" => Some(Language::Pt),
            "nl" => Some(Language::Nl),
            "pl" => Some(Language::Pl),
            _ => None,
        }
    }

    /// Detect the user's system locale automatically, falling back to English.
    pub fn detect_system() -> Self {
        if let Some(locale) = sys_locale::get_locale()
            && let Some(lang) = Self::from_code(&locale)
        {
            return lang;
        }
        Language::En
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Language::En => &en::STRINGS,
            Language::It => &it::STRINGS,
            Language::Es => &es::STRINGS,
            Language::Fr => &fr::STRINGS,
            Language::De => &de::STRINGS,
            Language::Pt => &pt::STRINGS,
            Language::Nl => &nl::STRINGS,
            Language::Pl => &pl::STRINGS,
        }
    }
}

/// Complete compile-time-verified translation table for every UI element.
pub struct Strings {
    pub app_tagline: &'static str,
    // Toolbar & navigation
    pub scan_folder: &'static str,
    pub rescan: &'static str,
    pub cancel_scan: &'static str,
    pub home_drives: &'static str,
    pub up_level: &'static str,
    pub back: &'static str,
    pub export: &'static str,
    pub safe_mode: &'static str,
    pub safe_mode_tooltip: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,
    pub size_logical: &'static str,
    pub size_allocated: &'static str,
    pub unit_binary: &'static str,
    pub unit_decimal: &'static str,
    pub settings: &'static str,
    pub about: &'static str,
    // Tabs / Views
    pub tab_overview: &'static str,
    pub tab_treemap: &'static str,
    pub tab_sunburst: &'static str,
    pub tab_top_files: &'static str,
    pub tab_extensions: &'static str,
    pub tab_age: &'static str,
    pub tab_duplicates: &'static str,
    pub tab_skipped: &'static str,
    // Home / Drives
    pub drives_title: &'static str,
    pub drives_subtitle: &'static str,
    pub quick_locations: &'static str,
    pub quick_home: &'static str,
    pub quick_downloads: &'static str,
    pub quick_documents: &'static str,
    pub quick_desktop: &'static str,
    pub custom_path_placeholder: &'static str,
    pub scan_button: &'static str,
    pub drive_used: &'static str,
    pub drive_free: &'static str,
    pub drive_total: &'static str,
    pub trust_banner_title: &'static str,
    pub trust_banner_body: &'static str,
    // Scanning status
    pub scanning_title: &'static str,
    pub files_label: &'static str,
    pub folders_label: &'static str,
    pub scanned_label: &'static str,
    pub skipped_label: &'static str,
    pub elapsed_label: &'static str,
    pub restricted_badge: &'static str,
    // Table columns
    pub col_name: &'static str,
    pub col_size: &'static str,
    pub col_allocated: &'static str,
    pub col_percent: &'static str,
    pub col_files: &'static str,
    pub col_folders: &'static str,
    pub col_modified: &'static str,
    pub col_extension: &'static str,
    pub col_path: &'static str,
    pub col_category: &'static str,
    pub col_reason: &'static str,
    // Search & filter
    pub search_placeholder: &'static str,
    pub min_size_placeholder: &'static str,
    pub clear_filter: &'static str,
    pub filter_matches: &'static str,
    // Context menu & actions
    pub action_zoom_in: &'static str,
    pub action_reveal: &'static str,
    pub action_open: &'static str,
    pub action_copy_path: &'static str,
    pub action_trash: &'static str,
    pub action_delete_perm: &'static str,
    pub safe_mode_blocked: &'static str,
    // Confirm dialogs
    pub confirm_trash_title: &'static str,
    pub confirm_trash_body: &'static str,
    pub confirm_delete_title: &'static str,
    pub confirm_delete_body: &'static str,
    pub confirm_cancel: &'static str,
    pub confirm_proceed: &'static str,
    // Visualizations
    pub treemap_color_category: &'static str,
    pub treemap_color_depth: &'static str,
    pub treemap_hint: &'static str,
    pub sunburst_hint: &'static str,
    pub top_files_title: &'static str,
    pub extensions_title: &'static str,
    pub categories_title: &'static str,
    pub age_title: &'static str,
    pub age_buckets: [&'static str; 6],
    // Duplicates
    pub dup_title: &'static str,
    pub dup_subtitle: &'static str,
    pub dup_min_size: &'static str,
    pub dup_scan_btn: &'static str,
    pub dup_scanning: &'static str,
    pub dup_none_found: &'static str,
    pub dup_reclaimable: &'static str,
    pub dup_groups: &'static str,
    pub dup_copies: &'static str,
    // Skipped / Restricted
    pub skipped_title: &'static str,
    pub skipped_subtitle: &'static str,
    pub skipped_none: &'static str,
    pub reason_permission: &'static str,
    pub reason_virtual_fs: &'static str,
    pub reason_cross_fs: &'static str,
    pub reason_io_error: &'static str,
    // Settings & Scan options
    pub opt_same_fs: &'static str,
    pub opt_skip_virtual: &'static str,
    pub opt_follow_symlinks: &'static str,
    pub opt_include_hidden: &'static str,
    pub opt_dedup_hardlinks: &'static str,
    pub export_json: &'static str,
    pub export_csv: &'static str,
    pub export_html: &'static str,
    pub export_md: &'static str,
    pub export_success: &'static str,
    // Categories
    pub cat_video: &'static str,
    pub cat_audio: &'static str,
    pub cat_image: &'static str,
    pub cat_archive: &'static str,
    pub cat_document: &'static str,
    pub cat_code: &'static str,
    pub cat_executable: &'static str,
    pub cat_database: &'static str,
    pub cat_disk_image: &'static str,
    pub cat_font: &'static str,
    pub cat_other: &'static str,
    // Footer / About
    pub about_body: &'static str,
    pub status_ready: &'static str,
    pub status_copied: &'static str,
    pub status_trashed: &'static str,
    pub status_deleted: &'static str,
    pub hardlink_saved: &'static str,
}

impl Strings {
    pub fn category_name(&self, cat: FileCategory) -> &'static str {
        match cat {
            FileCategory::Video => self.cat_video,
            FileCategory::Audio => self.cat_audio,
            FileCategory::Image => self.cat_image,
            FileCategory::Archive => self.cat_archive,
            FileCategory::Document => self.cat_document,
            FileCategory::Code => self.cat_code,
            FileCategory::Executable => self.cat_executable,
            FileCategory::Database => self.cat_database,
            FileCategory::DiskImage => self.cat_disk_image,
            FileCategory::Font => self.cat_font,
            FileCategory::Other => self.cat_other,
        }
    }
}
