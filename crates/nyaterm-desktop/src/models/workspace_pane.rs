//! GPUI resize state over the shared workspace tree contracts.
use gpui::Pixels;
pub(crate) use nyaterm_core::workspace_layout::pane::{
    SmartSplitMode, WorkspacePaneNode, WorkspaceSplitDirection, WorkspaceSplitState, uuid_v4_like,
};

#[derive(Debug, Clone)]
pub(crate) struct WorkspaceSplitResizeState {
    pub(crate) split_id: String,
    pub(crate) direction: WorkspaceSplitDirection,
    pub(crate) start_pos: Pixels,
    pub(crate) start_ratio: u8,
    pub(crate) container_size: f32,
}

/// Which edges of the workspace card a terminal surface touches.
///
/// GPUI's content mask is rectangular, so the workspace container cannot clip a
/// terminal background to its rounded corners. Each leaf paints only the corners
/// that sit on the workspace outline; internal split edges stay square.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct WorkspaceCorners {
    pub(crate) top: bool,
    pub(crate) bottom: bool,
    pub(crate) left: bool,
    pub(crate) right: bool,
}

impl WorkspaceCorners {
    pub(crate) const ALL: Self = Self {
        top: true,
        bottom: true,
        left: true,
        right: true,
    };
    pub(crate) const NONE: Self = Self {
        top: false,
        bottom: false,
        left: false,
        right: false,
    };

    /// A horizontal divider stacks children vertically: the first keeps the top
    /// edge, the second keeps the bottom edge.
    pub(crate) fn split_horizontal(self) -> (Self, Self) {
        (
            Self {
                bottom: false,
                ..self
            },
            Self { top: false, ..self },
        )
    }

    /// A vertical divider places children side by side: the first keeps the left
    /// edge, the second keeps the right edge.
    pub(crate) fn split_vertical(self) -> (Self, Self) {
        (
            Self {
                right: false,
                ..self
            },
            Self {
                left: false,
                ..self
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::WorkspaceCorners;

    #[test]
    fn horizontal_split_keeps_outer_vertical_edges_and_divides_top_bottom() {
        let (first, second) = WorkspaceCorners::ALL.split_horizontal();
        assert_eq!(
            first,
            WorkspaceCorners {
                bottom: false,
                ..WorkspaceCorners::ALL
            }
        );
        assert_eq!(
            second,
            WorkspaceCorners {
                top: false,
                ..WorkspaceCorners::ALL
            }
        );
        // The shared edge is internal on both sides, so neither child rounds it.
        assert!(!first.bottom && !second.top);
    }

    #[test]
    fn vertical_split_keeps_outer_horizontal_edges_and_divides_left_right() {
        let (first, second) = WorkspaceCorners::ALL.split_vertical();
        assert!(first.left && first.top && first.bottom && !first.right);
        assert!(second.right && second.top && second.bottom && !second.left);
    }

    #[test]
    fn nested_splits_only_leave_corners_on_the_workspace_outline() {
        // Right half of a vertical split, then split horizontally: only the
        // bottom-right leaf sits on the workspace's bottom-right corner. The
        // top-right leaf still owns the top-right corner, so it keeps both of
        // its outline edges (top and right) and drops only the shared bottom.
        let (_, right) = WorkspaceCorners::ALL.split_vertical();
        let (right_top, right_bottom) = right.split_horizontal();
        assert_eq!(
            right_top,
            WorkspaceCorners {
                top: true,
                right: true,
                ..WorkspaceCorners::NONE
            }
        );
        assert_eq!(
            right_bottom,
            WorkspaceCorners {
                bottom: true,
                right: true,
                ..WorkspaceCorners::NONE
            }
        );
    }
}
