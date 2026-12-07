/// Phase 2 domain model for an auto-opened dropdown screenshot inside a web capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropdownShot {
    pub index: usize,
    pub label: String,
    pub selector: String,
    pub image_rel_path: String,
}

/// Phase 2 domain model for a named webpage HTML + dropdown capture package saved on C:.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureRecord {
    pub name: String,
    pub url: String,
    pub captured_at_iso: String,
    pub viewport: (u32, u32),
    pub dropdowns: Vec<DropdownShot>,
}

/// Phase 2 domain model representing an open IDE workspace target (Antigravity, VS Code, Cursor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdeWorkspaceTarget {
    pub ide_name: String,
    pub project_name: String,
    pub root_path: String,
}
