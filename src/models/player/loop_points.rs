/// Points A et B d'un titre, en secondes ; `None` : le début ou la fin du titre.
#[derive(Debug, Clone, Copy, Default, PartialEq, sqlx::FromRow)]
pub struct LoopPoints {
    #[sqlx(rename = "start_at")]
    pub start: Option<f64>,
    #[sqlx(rename = "end_at")]
    pub end: Option<f64>,
}

impl LoopPoints {
    pub fn is_empty(&self) -> bool {
        self.start.is_none() && self.end.is_none()
    }

    pub fn get(&self, edge: LoopEdge) -> Option<f64> {
        match edge {
            LoopEdge::A => self.start,
            LoopEdge::B => self.end,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopEdge {
    A,
    B,
}

impl LoopEdge {
    pub fn letter(self) -> &'static str {
        match self {
            LoopEdge::A => "A",
            LoopEdge::B => "B",
        }
    }
}

/// D'où viennent les points appliqués.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopSource {
    Library,
    Tags,
    Unset,
}
